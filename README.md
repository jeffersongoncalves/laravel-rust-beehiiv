![Laravel Rust beehiiv](banners/laravel-rust-beehiiv.png)

# Laravel Rust beehiiv

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-beehiiv?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-beehiiv/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-beehiiv/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-beehiiv/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-beehiiv?style=flat-square)](LICENSE.md)

[beehiiv](https://www.beehiiv.com/) API v2 client for [Laravel for Rust](https://laravel.com/rust): publications, subscriptions, posts, segments, automations and the referral program.

Rust port of [jeffersongoncalves/laravel-beehiiv](https://github.com/jeffersongoncalves/laravel-beehiiv).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-beehiiv = { git = "https://github.com/jeffersongoncalves/laravel-rust-beehiiv" }
```

```rust
providers.add(laravel_rust_beehiiv::BeehiivServiceProvider);
```

| Env | Default | |
|---|---|---|
| `BEEHIIV_API_KEY` | empty | Sent as a bearer token |
| `BEEHIIV_PUBLICATION_ID` | unset | The publication calls use (`pub_...`) |
| `BEEHIIV_DEFAULT_LIMIT` | `10` | Page size of list calls |
| `BEEHIIV_API_URL` | `https://api.beehiiv.com/v2` | |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_beehiiv::Beehiiv;
use serde_json::json;

async fn subscribe(beehiiv: Inject<Beehiiv>) -> laravel::Result<()> {
    beehiiv
        .subscriptions()
        .create(json!({ "email": "ann@example.com", "send_welcome_email": true }))
        .await?;
    let posts = beehiiv.posts().list(&[("status", "confirmed".into())]).await?;
    let other = beehiiv.publication("pub_other").subscriptions().list(&[]).await?;
    Ok(())
}
```

| Call | |
|---|---|
| `publications()`, `current_publication()` | |
| `subscriptions()` | `list(filters)`, `get`, `create`, `update`, `delete` (filters: `email`, `status`, `tier`, `cursor`, `expand[]`, `limit`) |
| `posts()` | `list(filters)`, `get`, `create`, `delete` (filters: `status`, `cursor`, `limit`) |
| `segments()`, `segment(id)`, `automations()`, `automation(id)`, `referral_program()` | |

`publication(id)` gives a client for another publication. Every call returns the API's JSON as `serde_json::Value`; `get/post/put/delete` reach any other endpoint.

## Errors

`Result<Value, BeehiivError>`: `InvalidArgument` (no publication id, missing `email` or `title`; nothing was sent), `Api { status, message, body }` with beehiiv's `message` or first error title, `Http(..)`.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
