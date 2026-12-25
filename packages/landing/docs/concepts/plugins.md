# Plugins

A plugin describes one tool family: its name, the executables it provides, and
how versions are fetched or built.

## Builtin plugins

| Plugin   | Provides                               | Source               |
| -------- | -------------------------------------- | -------------------- |
| `node`   | `node`, `npm`, `npx`, `corepack`       | nodejs.org dist      |
| `python` | `python`, `python3`, `pip`, `pip3`     | python.org           |
| `go`     | `go`, `gofmt`                          | go.dev               |
| `rust`   | `cargo`, `rustc`, `rustfmt`, `rustdoc` | static.rust-lang.org |
| `java`   | `java`, `javac`                        | Adoptium (Temurin)   |
| `kotlin` | `kotlin`, `kotlinc`                    | JetBrains releases   |
| `swift`  | `swift`, `swiftc`                      | metadata only — see note |
| `bun`    | `bun`, `bunx`                          | oven-sh/bun releases |
| `deno`   | `deno`                                 | denoland/deno releases |
| `ruby`   | `ruby`, `gem`                          | ruby-build (source)  |

`java` installs Temurin JDK archives from the Adoptium API; `kotlin` installs
`kotlin-compiler` archives from JetBrains GitHub releases; `bun` and `deno`
install single-binary archives from their GitHub releases (all checksum
verified). `ruby` builds CRuby from source via
[ruby-build](https://github.com/rbenv/ruby-build) — it needs a C toolchain
(`gcc`/`make`) and takes several minutes. `swift` is registered so pins and
`ovm plugins` list it, but `ovm install swift` is not supported — Swift
toolchains are platform/pkg managed and are best handled by
[swiftly](https://swift.org/install).

Run `ovm plugins` to list the registry as loaded on your machine.

## Plugin kinds

- `download` — fetch a versioned archive from a URL template and unpack it.
- `command` — install via an external command (e.g. a distro package or a custom
  script).

## Custom plugins

Drop `*.toml` files into `$OVM_HOME/plugins/`:

```toml
name = "deno"
executables = ["deno"]
kind = "download"
url_template = "https://github.com/denoland/deno/releases/download/v{version}/deno-{target}.zip"
```

See [custom plugins](../guides/custom-plugins.md) for the full format.
