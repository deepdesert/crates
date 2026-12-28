# Changelog

## [0.2.1](https://github.com/deepdesert/crates/compare/mentat-v0.2.0...mentat-v0.2.1) (2026-12-27)


### Bug Fixes

* keep a conversation going when its program ends or hangs ([6ec032d](https://github.com/deepdesert/crates/commit/6ec032da6c2beb2f169fe56a3fad7e943c885c77))

## [0.2.0](https://github.com/deepdesert/crates/compare/mentat-v0.1.0...mentat-v0.2.0) (2026-12-27)


### ⚠ BREAKING CHANGES

* chat::Setup has a new field, effort. A setup that names every field has to name it too, or end with ..Setup::default().

### Features

* name the models and the efforts of a plan ([c3f5f08](https://github.com/deepdesert/crates/commit/c3f5f08a96a9fb4a37b0ced758c1734c08e3f190))
