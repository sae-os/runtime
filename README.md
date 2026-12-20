# SaeOS runtime

The C library and dynamic linker for [SaeOS](https://github.com/sae-os/distribution).

## Development

Follow the [distribution build guide](https://github.com/sae-os/distribution/blob/main/docs/build.md).
Edit this project at `sources/runtime` and run the following from the distribution root.

```sh
make defconfig
cargo test -p host-tests exec_tests
```

Run `reuse lint` here. Create your branch and pull request in this repository.
For linked changes, test the combined workspace and reference the related pull requests.

## Licensing

See [AUTHORS](AUTHORS), [AGPL-3.0-only](LICENSE) and [file-level terms](REUSE.toml).
