# Quickstart

## Install and pin a tool

```bash
ovm install node@22
ovm use node 22            # user default
ovm use node 22 --path     # or pin the current project
```

## Use it

Once `~/.ovm/shims` is on your `PATH`, executables just work:

```bash
node --version   # resolves to the pinned version
npm --version
which node       # prints the shim path
```

## Check resolution

```bash
ovm current node     # resolved version + source (project/user/lock)
ovm list             # everything installed
ovm ls-remote node   # versions available upstream
ovm doctor           # paths and configuration sanity check
```

## Lock a project

```bash
ovm lock            # write ovm.lock from resolved pins
```

Commit `ovm.lock` so every checkout resolves identical versions.
