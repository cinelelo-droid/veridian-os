# V3E evidence index (one row per log file)

Set equality holds: LOG_HASHES paths = EVIDENCE-INDEX paths =
git ls-files V3E/logs/** minus manifest files
(LOG_HASHES.sha256 and the v3e-manifest-closure tuple).

path	kind	tuple_id	bytes	sha256
logs/V3E-negative-controls.result.tsv	result.tsv	V3E-negative-controls	6069	d9d39869d1b91e49eac543ca02d44a35516e4caf3a9f9e7ea404f226909462bb
logs/v3e-negative-controls.command.txt	command.txt	v3e-negative-controls	68	9c2be66ef5f7281dcadb88b2599711bd06c960320b04cd90d3fd94e43cdb3baf
logs/v3e-negative-controls.cwd.txt	cwd.txt	v3e-negative-controls	132	b1c7739ebc8981b3c4bd602ac1bf105e7a21a219eeb0bd17778a7b8a0b29ddc1
logs/v3e-negative-controls.environment.txt	environment.txt	v3e-negative-controls	263	1ec0632001bc715f1f213cf099367265d2ad575dd1683162d155e1c178414ee6
logs/v3e-negative-controls.exit	exit	v3e-negative-controls	2	9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86aa
logs/v3e-negative-controls.raw.log	raw.log	v3e-negative-controls	1960	525a03fd5aee9d04c3eebb72162dcf2c31b64ba542fb68d57a2bfbf964c77690
logs/v3e-positive-verifier.command.txt	command.txt	v3e-positive-verifier	62	56bb679c91a795a709f83c1c8036e381ba1b01eea038ee203b76d616a51efacc
logs/v3e-positive-verifier.cwd.txt	cwd.txt	v3e-positive-verifier	132	b1c7739ebc8981b3c4bd602ac1bf105e7a21a219eeb0bd17778a7b8a0b29ddc1
logs/v3e-positive-verifier.environment.txt	environment.txt	v3e-positive-verifier	263	36c650f2fc48c8e746517cd9cf988846ec4be99546ea3182a0ea71945974c964
logs/v3e-positive-verifier.exit	exit	v3e-positive-verifier	2	9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86aa
logs/v3e-positive-verifier.raw.log	raw.log	v3e-positive-verifier	1472	23e01f59ba8d32e1b28904fb4ee7bd5366d80915c01cd1b5769da0ba1a46d7f1
logs/v3e-preflight.command.txt	command.txt	v3e-preflight	961	4a7a341ea884ce1545ffcce9cfa256a6866a55ca8eef9dc255a81bf3df4ad4d3
logs/v3e-preflight.cwd.txt	cwd.txt	v3e-preflight	128	7227059fa47c512003532747b1393f20f75dc31f92a30be6ec7aaee9f37ecd65
logs/v3e-preflight.environment.txt	environment.txt	v3e-preflight	263	dce1f8b8a2b0c8918384ab56a03b4c0a0e70139948d120def6c10d00b2a739d8
logs/v3e-preflight.exit	exit	v3e-preflight	2	9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86aa
logs/v3e-preflight.raw.log	raw.log	v3e-preflight	4237	62d41e2041a44606839567ca0842f91912b89c91fab240a66c2d13662337cf50
logs/v3e-schema-verification.command.txt	command.txt	v3e-schema-verification	61	0de32cbf9d5653d5c7589e147afe1d89c2737bfe82189a8d621b2214c9f91022
logs/v3e-schema-verification.cwd.txt	cwd.txt	v3e-schema-verification	132	b1c7739ebc8981b3c4bd602ac1bf105e7a21a219eeb0bd17778a7b8a0b29ddc1
logs/v3e-schema-verification.environment.txt	environment.txt	v3e-schema-verification	263	4267fa653729e7dde1f4119b87549aaf15f42d622a9b7205b97aa6ce4aa53338
logs/v3e-schema-verification.exit	exit	v3e-schema-verification	2	9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86aa
logs/v3e-schema-verification.raw.log	raw.log	v3e-schema-verification	44	ac0c47e3650983125141f338ace9ddf2e413771a18b01ab12de4cedce847e7c6
logs/v3e-source-survey.command.txt	command.txt	v3e-source-survey	61	2fc07e9970449fe70e74749684a75d2a1845c47f69d6af16ec5b7ad42b2d28e0
logs/v3e-source-survey.cwd.txt	cwd.txt	v3e-source-survey	132	b1c7739ebc8981b3c4bd602ac1bf105e7a21a219eeb0bd17778a7b8a0b29ddc1
logs/v3e-source-survey.environment.txt	environment.txt	v3e-source-survey	263	6d518db315949806aad9e65dc69506dc82721b373ac61306ce906c79151576e4
logs/v3e-source-survey.exit	exit	v3e-source-survey	2	9a271f2a916b0b6ee6cecb2426f0b3206ef074578be55d9bc94f6f3fe3ab86aa
logs/v3e-source-survey.raw.log	raw.log	v3e-source-survey	325	bfaaab589220cebe663a36ef5e4c6de128b7eb0b90c339a18a001828efbd23fb
