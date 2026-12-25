# Installation

## From source

```bash
cargo install --path crates/ovm-cli --bin ovm
```

Or clone the repository and build with Cargo:

```bash
git clone https://github.com/hieudoanm/open.version.manager
cd open.version.manager
cargo build --release -p ovm-cli
# binary at target/release/ovm
```

## PATH setup

Run `ovm setup` once. It creates the shim directory (`~/.ovm/shims`) and prints
the line to add to your shell profile:

```bash
export PATH="$HOME/.ovm/shims:$PATH"
```

Add `OVM_HOME` to override the default `~/.ovm` location.

## Shells without the PATH line

You can also invoke tools explicitly without shims:

```bash
ovm exec node@22 --version
ovm exec python 3.13 -- pip list
```
