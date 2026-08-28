# PUBLICATION-1 Ledger

Date: 2026-08-28  
Owner: `leo7martins`  
Visibility: **PRIVATE** for every repository listed below. Public publication is
deferred as a separate decision.

## Repositories and pushed heads

The first push preserved all local branches and tags. Main also preserved every
`refs/seals/*` ref. The documentation follow-up was committed and pushed on the
currently checked-out branch in each repository; these are the resulting heads:

| Repository | URL | Branch | Documentation-pushed HEAD |
|---|---|---|---|
| `veridian-os` | https://github.com/leo7martins/veridian-os | `master` | `c0242793238b9cefb3fcb97f7e1cc9473078d28d` |
| `veridian-platform-model-sandbox` | https://github.com/leo7martins/veridian-platform-model-sandbox | `platform-model-p0p1` | `d602b8eaba41ed319e2c98bb6df21fadd0080f65` |
| `veridian-device-broker-sandbox` | https://github.com/leo7martins/veridian-device-broker-sandbox | `master` | `75533de299edf36fa3b1d4002e0fda0ec3dcf0d6` |
| `veridian-virtio-core-sandbox` | https://github.com/leo7martins/veridian-virtio-core-sandbox | `main` | `82fc3cb1acba3811e2146769ef13a2a9b7b72939` |
| `veridian-dma-domain-sandbox` | https://github.com/leo7martins/veridian-dma-domain-sandbox | `main` | `c7c74d34692c056242eafcae54a2527c30bbfba8` |
| `veridian-component-manifest-sandbox` | https://github.com/leo7martins/veridian-component-manifest-sandbox | `main` | `12d9ae2d7aa909108631aae9fcd3fc144eded8cf` |

## Pinned verification targets

- Main `refs/seals/r02b-i3b-head` → `4d69764b517be78eac1305c93c4fa8737abf8f5a`.
- Main `refs/seals/r02b-i3ar2-evidence` → `552c5e7dcd6f4e88de99d3313360ad5a4e56df1f`.
- Platform model `refs/heads/platform-model-p0p1` → `9ebc6700944e100526195cfb71a94268105a908d`.
- Device broker `refs/heads/master` → `143fb827235bb1b897205ffa5b93385bcb2f25f7`.
- VirtIO core `refs/heads/main` → `11b09fe335bf0b47ebd00b7849f95c634feb2f74`.
- DMA domain `refs/heads/main` → `82cea5498371193527c5a23bf9c6393ea20f0b46`.
- Component manifest `refs/heads/main` → `5d3c1a46e034f3c3dd56b0ce53b228edd023d382`.

The six repositories were cloned into neutral WSL mirror destinations before
the documentation commits. The pinned refs above resolved exactly in those
mirrors. The symbolic mirror `HEAD` for main was GitHub's automatically chosen
`audit/r02bi3af0w-clean` branch (`b1a3be723fe0a8bf040f338dde847d9f663450d0`);
the release pin is the explicit sealed ref listed above.

## Secret scan

Tool: `gitleaks 8.30.1`, command `gitleaks detect --source . --no-banner`.

- `veridian-device-broker-sandbox`, `veridian-dma-domain-sandbox`,
  `veridian-virtio-core-sandbox`, and `veridian-component-manifest-sandbox`:
  no leaks found.
- `veridian-os`: one `generic-api-key` finding in historical prose at
  `kernel/logs/phase2/s7/S7-BLOCKER.md:19`; it is the ordinary phrase
  “missing/double”, not a credential.
- `veridian-platform-model-sandbox`: two `generic-api-key` findings in
  historical prose at `README.md:65` and `docs/P2_TEST_INVENTORY.md:12`; both
  are the ordinary phrase “corpus/mutation”, not credentials.
- The requested credential regex produced no current-tree matches in the
  tracked source/evidence sweep. The literal recursive grep over main was
  stopped after it began traversing a 14.5-GB generated `target` tree; no hit
  was observed before stopping, and the bounded tracked sweep was clean.

No live credential was found, so no rotation, history rewrite, ref deletion, or
force-push was performed.
