"""Private build directories and Cargo binary provenance for BASE-01.

These checks guard accidental cache reuse. Cargo, the compiler and cooperating
processes running as this user remain trusted; this is not build attestation.
"""
import hashlib
import json
from pathlib import Path
import shutil
import tempfile

POLICY = "private-per-campaign-v1"
OWNER = ".veridian-build-target.json"


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def source_digest(pins):
    return hashlib.sha256(json.dumps(pins, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def allocate_target(base, checkout, pins, toolchain):
    base, checkout = Path(base).resolve(), Path(checkout).resolve()
    if base.is_relative_to(checkout):
        raise ValueError("build target parent must be outside the checkout")
    base.mkdir(parents=True, exist_ok=True)
    target = Path(tempfile.mkdtemp(prefix="baseline-", dir=base))
    owner = dict(policy=POLICY, base=str(base), directory=str(target),
                 checkout=str(checkout), source_sha256=source_digest(pins), toolchain=toolchain)
    with (target / OWNER).open("x") as f:
        json.dump(owner, f, indent=2)
        f.write("\n")
    return target, dict(owner, owner_sha256=sha(target / OWNER), owner_snapshot="build-target.json")


def verify_owner(cache, raw):
    if cache.get("policy") != POLICY:
        raise ValueError("receipt has no private build-target provenance")
    target, base = Path(cache["directory"]), Path(cache["base"])
    if not target.is_absolute() or target.parent != base or not target.name.startswith("baseline-"):
        raise ValueError("invalid private build-target location")
    if hashlib.sha256(raw).hexdigest() != cache["owner_sha256"]:
        raise ValueError("build-target owner changed")
    expected = {key: value for key, value in cache.items() if key not in {"owner_sha256", "owner_snapshot"}}
    if json.loads(raw) != expected:
        raise ValueError("build-target owner does not match the campaign")


def verify_live_owner(cache):
    target = Path(cache["directory"])
    if target.is_symlink():
        raise ValueError("private build target became a symlink")
    verify_owner(cache, (target / OWNER).read_bytes())


def owned_path(directory, name):
    directory = Path(directory).resolve()
    path = (directory / name).resolve()
    if not path.is_relative_to(directory) or path == directory:
        raise ValueError("artifact path leaves its owned directory")
    return path


def primary_artifact(text, cache, spec):
    events = []
    for line in text.splitlines():
        if line.startswith("{"):
            events.append(json.loads(line))
    finished = [e for e in events if e.get("reason") == "build-finished"]
    if len(finished) != 1 or finished[0].get("success") is not True:
        raise ValueError("Cargo did not report one successful build-finished event")
    artifacts = [e for e in events if e.get("reason") == "compiler-artifact"
                 and e.get("target", {}).get("name") == spec["binary"]
                 and e.get("target", {}).get("kind") == ["bin"]]
    if len(artifacts) != 1:
        raise ValueError("Cargo did not report one primary binary artifact: " + spec["binary"])
    artifact = artifacts[0]
    checkout = Path(cache["checkout"])
    if Path(artifact["manifest_path"]).resolve() != checkout / spec["package"] / "Cargo.toml":
        raise ValueError("Cargo artifact belongs to another checkout")
    if Path(artifact["target"]["src_path"]).resolve() != checkout / spec["package"] / "src/main.rs":
        raise ValueError("Cargo primary source does not match the requested package")
    if artifact.get("fresh") is not False:
        raise ValueError("primary binary was reused from cache instead of compiled")
    executable = artifact.get("executable")
    if not executable or not Path(executable).is_absolute():
        raise ValueError("Cargo primary executable is missing or relative")
    expected = owned_path(cache["directory"], spec["executable"])
    if Path(executable).resolve() != expected or executable not in artifact["filenames"]:
        raise ValueError("Cargo executable leaves the expected private target")
    if not set(spec["features"]).issubset(artifact["features"]):
        raise ValueError("Cargo artifact lacks the requested features")
    return artifact


def capture(log, cache, spec, output):
    verify_live_owner(cache)
    artifact = primary_artifact(Path(log).read_text(), cache, spec)
    executable = Path(artifact["executable"])
    if executable.is_symlink() or not executable.is_file():
        raise ValueError("Cargo executable must be a regular file")
    snapshot = owned_path(output, spec["snapshot"])
    snapshot.parent.mkdir(parents=True, exist_ok=True)
    with executable.open("rb") as source, snapshot.open("xb") as target:
        shutil.copyfileobj(source, target)
    digest = sha(snapshot)
    if digest != sha(executable):
        raise ValueError("Cargo executable changed during capture")
    return dict(spec=spec, cargo=artifact, source_sha256=cache["source_sha256"],
                snapshot=spec["snapshot"], sha256=digest)


def verify_builds(directory, data, plan):
    """Verify archived outputs; later profiles may overwrite Cargo's binaries."""
    directory = Path(directory)
    cache = data.get("build_cache")
    if not isinstance(cache, dict):
        raise ValueError("receipt has no private build-target provenance")
    verify_owner(cache, owned_path(directory, cache["owner_snapshot"]).read_bytes())
    if cache["source_sha256"] != source_digest(data["source_sha256"]):
        raise ValueError("build cache is bound to another source inventory")
    snapshots = {}
    for name, spec in plan.items():
        steps = [step for step in data["steps"] if step["name"] == name]
        if len(steps) != 1 or steps[0]["exit"] != 0 or steps[0]["timed_out"]:
            raise ValueError("missing or unsuccessful build: " + name)
        step = steps[0]
        log = owned_path(directory, step["log"])
        if sha(log) != step["log_sha256"]:
            raise ValueError("build log changed: " + name)
        provenance = step["build_provenance"]
        if provenance["spec"] != spec or provenance["source_sha256"] != cache["source_sha256"]:
            raise ValueError("build inputs changed: " + name)
        if provenance["cargo"] != primary_artifact(log.read_text(), cache, spec):
            raise ValueError("Cargo artifact metadata changed: " + name)
        if provenance["snapshot"] != spec["snapshot"]:
            raise ValueError("unexpected artifact snapshot: " + name)
        snapshot = owned_path(directory, spec["snapshot"])
        if sha(snapshot) != provenance["sha256"]:
            raise ValueError("artifact snapshot changed: " + name)
        snapshots[name] = snapshot
    return snapshots


def verify_image(directory, data, plan):
    snapshots = verify_builds(directory, data, plan)
    expected = {
        "EFI/BOOT/BOOTX64.EFI": ("build-bootloader", "copy"),
        "EFI/veridian/init.elf": ("build-init", "copy"),
        "EFI/veridian/kernel.bin": ("build-component-lifecycle", "objcopy"),
    }
    if set(data["image_build_inputs"]) != set(expected):
        raise ValueError("image build-input inventory changed")
    if set(data["image_sha256"]) != set(expected) | {"EFI/veridian/initramfs.tar"}:
        raise ValueError("image member inventory changed")
    for member, digest in data["image_sha256"].items():
        if sha(owned_path(Path(directory) / "esp", member)) != digest:
            raise ValueError("image member changed: " + member)
    for member, (step, transform) in expected.items():
        binding = data["image_build_inputs"][member]
        digest = sha(snapshots[step])
        if binding != dict(step=step, snapshot_sha256=digest, transform=transform):
            raise ValueError("image build-input binding changed: " + member)
        if transform == "copy" and data["image_sha256"][member] != digest:
            raise ValueError("staged binary is not its verified snapshot: " + member)
    objcopy = [s for s in data["steps"] if s["name"] == "objcopy-lifecycle"]
    if len(objcopy) != 1 or objcopy[0]["exit"] != 0 or objcopy[0]["timed_out"]:
        raise ValueError("missing or unsuccessful kernel transformation")
    expected_args = ["-O", "binary", str(snapshots["build-component-lifecycle"]),
                     str(owned_path(Path(directory) / "esp", "EFI/veridian/kernel.bin"))]
    if objcopy[0]["argv"][1:] != expected_args:
        raise ValueError("objcopy did not consume the verified kernel snapshot")
    if sha(owned_path(directory, objcopy[0]["log"])) != objcopy[0]["log_sha256"]:
        raise ValueError("objcopy log changed")
