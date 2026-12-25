# Lockfiles

`ovm.lock` records the **resolved** versions for a project, so every checkout
gets identical toolchains even when pins are ranges.

## Generate

```bash
ovm lock            # all pinned tools
ovm lock node       # just node
```

## Format

```toml
[tools]
node = "22.11.0"
python = "3.13.1"
```

## Resolution order

When a lock entry exists for a tool, it wins over the requirement in
`.ovm.toml`/`.tool-versions` — regenerate it (`ovm lock`) after changing pins.

## CI usage

Commit `ovm.lock` alongside `.ovm.toml`. In CI, run `ovm setup`, `ovm install`
for the locked versions, and the shims resolve automatically.
