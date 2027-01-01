# Loi Tran's Rust Kitchen Sink

The purpose of this project is to explore all the things possible with Rust via examples.

It includes binaries ready to install

- Type State
- Dependency Injection
- Desktop App
- Tray Icon
- Server(GRPC)

## Docs

```sh
cargo doc -p estate --open
cargo doc --bin estate --open
cargo doc --bins --package --open
```

```sh
cargo build \
  --target wasm32-unknown-unknown \
  --manifest-path crates/estate/Cargo.toml
```

## To experiment

- [Verter](https://github.com/pikax/verter)
