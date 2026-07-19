# V2C.R1/R2 Package Set Comparison

## Baseline Packages (14)

```
init
libveridian
llm_agent
microtensor-core
microtensor-kv-cache
read_elf
registry
veridian-bootloader
veridian-fault-injection
veridian-kernel
veridian-shared
veridian-state-machine
veridian-validation-core
vision_agent
```

## Candidate Packages (15)

```
init
libveridian
llm_agent
microtensor-core
microtensor-kv-cache
read_elf
registry
veridian-bootloader
veridian-fault-injection
veridian-kernel
veridian-shared
veridian-state-machine
veridian-trace
veridian-validation-core
vision_agent
```

## Difference

- Candidate-only: `veridian-trace`
- Baseline-only: (none)

## Verification

```
candidate package set = baseline package set + veridian-trace
```

**PASS**: No other workspace member appeared or disappeared.
