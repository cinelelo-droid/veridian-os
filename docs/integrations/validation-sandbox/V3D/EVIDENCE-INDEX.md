# V3D evidence index (one row per log file)

Set equality holds: LOG_HASHES paths = EVIDENCE-INDEX paths =
git ls-files V3D/logs/** minus manifest files
(LOG_HASHES.sha256 and the v3d-manifest-closure tuple).

path	kind	tuple_id	bytes	sha256
logs/V3D-negative-controls.result.tsv	result.tsv	V3D-negative-controls	6131	62fe0ff26835eb9a389ee758ff8c277eb3db4c39947a707c2f8c8e6d08918ca0
logs/v3d-negative-controls.command.txt	command.txt	v3d-negative-controls	72	251da4dbe5d319cbe911cdcde241ec70a77bb4b561fa875d871e1507980cf87b
logs/v3d-negative-controls.cwd.txt	cwd.txt	v3d-negative-controls	128	7227059fa47c512003532747b1393f20f75dc31f92a30be6ec7aaee9f37ecd65
logs/v3d-negative-controls.environment.txt	environment.txt	v3d-negative-controls	263	e4df52bd7575ba93e8bbca5d2406f23e41972f6d287890cd20f5d7be797cdf3a
logs/v3d-negative-controls.exit	exit	v3d-negative-controls	2	9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86aa
logs/v3d-negative-controls.raw.log	raw.log	v3d-negative-controls	1951	5c01130a5039333bdf6e47d4927643d286897df8459f7d25c765a22619f63c96
logs/v3d-positive-verifier.command.txt	command.txt	v3d-positive-verifier	66	0a1f9262b9d8eea18f629ba61101bba0e8f9a2da0f79148e1d385e5f100cc6ad
logs/v3d-positive-verifier.cwd.txt	cwd.txt	v3d-positive-verifier	128	7227059fa47c512003532747b1393f20f75dc31f92a30be6ec7aaee9f37ecd65
logs/v3d-positive-verifier.environment.txt	environment.txt	v3d-positive-verifier	263	c3ddcd151908f69a33f02893837861e5e2c0fa9e9e34cad708c5eeea76e1ff35
logs/v3d-positive-verifier.exit	exit	v3d-positive-verifier	2	9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86aa
logs/v3d-positive-verifier.raw.log	raw.log	v3d-positive-verifier	1432	4104c60291afb1d1f380dd759b12ef8da2fdd9ca49abc63a20527cb7ae3db62b
logs/v3d-preflight.command.txt	command.txt	v3d-preflight	815	ac8af5b0554de3405c4373bfd9ee6c58e24420c07f4a7ec28a3b92b9ec425929
logs/v3d-preflight.cwd.txt	cwd.txt	v3d-preflight	128	7227059fa47c512003532747b1393f20f75dc31f92a30be6ec7aaee9f37ecd65
logs/v3d-preflight.environment.txt	environment.txt	v3d-preflight	263	ad6a805cbfba5ce65b582bc7a52f1eb945ac5ccddb546e29cc7e03c2e1d52a1a
logs/v3d-preflight.exit	exit	v3d-preflight	2	9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86aa
logs/v3d-preflight.raw.log	raw.log	v3d-preflight	2596	844e8e9507ee9bdb6e04cdb379e913da28cb4b997b8bed0b05cd8ba96a9bbedb
logs/v3d-schema-verification.command.txt	command.txt	v3d-schema-verification	65	12ff613132d6795d074b353effb8d3e45bff392cc7e3eb9f42b2d4867e9378fa
logs/v3d-schema-verification.cwd.txt	cwd.txt	v3d-schema-verification	128	7227059fa47c512003532747b1393f20f75dc31f92a30be6ec7aaee9f37ecd65
logs/v3d-schema-verification.environment.txt	environment.txt	v3d-schema-verification	263	8133aa622de0c1695c84fb0d5224ba7149a0c3a8bd27b00d40f6bb6b3aebe88b
logs/v3d-schema-verification.exit	exit	v3d-schema-verification	2	9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86aa
logs/v3d-schema-verification.raw.log	raw.log	v3d-schema-verification	40	a400d48917c5ea364e28dbd41634d7b6f7fe43761439007b63472cbcbc897461
logs/v3d-source-survey.command.txt	command.txt	v3d-source-survey	65	59a3590bede01b2e808d13e38b1f451d3ba7141ae9f805163baa6381025509df
logs/v3d-source-survey.cwd.txt	cwd.txt	v3d-source-survey	128	7227059fa47c512003532747b1393f20f75dc31f92a30be6ec7aaee9f37ecd65
logs/v3d-source-survey.environment.txt	environment.txt	v3d-source-survey	263	7b9c2b64e69ff71ca31807dbcba043cc8fa5a835debd65ca9285b536252638f6
logs/v3d-source-survey.exit	exit	v3d-source-survey	2	9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86aa
logs/v3d-source-survey.raw.log	raw.log	v3d-source-survey	483	bf35f3a725caeb0e8c95e75b1202feb96068cff74729c55eea20cec8877a9dba
