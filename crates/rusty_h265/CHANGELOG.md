# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.8.0](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.7.4...rusty_h265-v0.8.0) - 2026-11-28

### Added

- *(decoder)* decode 4:2:2 and 4:4:4 (HEVC range extensions) ([#19](https://github.com/Remade-With-Rust/rusty_h265/pull/19))

## [0.7.4](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.7.3...rusty_h265-v0.7.4) - 2026-11-27

### Added

- *(decoder)* decode 4:0:0 (monochrome) streams ([#17](https://github.com/Remade-With-Rust/rusty_h265/pull/17))

## [0.7.3](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.7.2...rusty_h265-v0.7.3) - 2026-11-26

### Added

- *(decoder)* admit range-extensions profile streams that use no RExt tool ([#15](https://github.com/Remade-With-Rust/rusty_h265/pull/15))

## [0.7.2](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.7.1...rusty_h265-v0.7.2) - 2026-11-23

### Other

- update Cargo.toml dependencies

## [0.7.1](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.7.0...rusty_h265-v0.7.1) - 2026-11-08

### Other

- dual-plane chroma interpolation and edge-padding kernels (-4.5% Ir inter)

## [0.7.0](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.6.2...rusty_h265-v0.7.0) - 2026-11-07

### Other

- performance tables for the instruction-count release
- cargo fmt and clippy clean
- [**breaking**] instruction-count campaign, 1.37-1.50x faster decode, bit-exact

## [0.6.2](https://github.com/Remade-With-Rust/rusty_h265/compare/rusty_h265-v0.6.1...rusty_h265-v0.6.2) - 2026-10-17

### Other

- update Cargo.toml dependencies
