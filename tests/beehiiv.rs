use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_beehiiv::{Beehiiv, BeehiivConfig, BeehiivError};
use serde_json::{Value, json};

fn beehiiv(publication: Option<&str>) -> Beehiiv {
    Beehiiv::new(BeehiivConfig {
        api_key: "key".into(),
        publication_id: publication.map(str::to_owned),
        ..BeehiivConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn calls_the_publication_endpoints() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "data": [] }));
            let b = beehiiv(Some("pub_1"));
            b.subscriptions()
                .list(&[("email", "a@b.c".into()), ("expand[]", "stats".into())])
                .await?;
            b.subscriptions()
                .create(json!({ "email": "a@b.c", "send_welcome_email": true }))
                .await?;
            b.publication("pub_2").posts().get("post_9").await?;
            b.referral_program().await?;
            b.publications().await?;

            let sent = http.sent();
            assert_eq!(
                sent[0].url(),
                "https://api.beehiiv.com/v2/publications/pub_1/subscriptions?limit=10&email=a%40b.c&expand%5B%5D=stats"
            );
            assert_eq!(sent[0].header("authorization"), Some("Bearer key"));
            assert_eq!(sent[1].json::<Value>().unwrap()["send_welcome_email"], true);
            assert_eq!(sent[2].url(), "https://api.beehiiv.com/v2/publications/pub_2/posts/post_9");
            assert_eq!(sent[3].url(), "https://api.beehiiv.com/v2/publications/pub_1/referral_program");
            assert_eq!(sent[4].url(), "https://api.beehiiv.com/v2/publications");
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(400)
                    .json(json!({ "errors": [{ "title": "Invalid email" }] })),
            );
            assert!(matches!(
                beehiiv(None).segments().await,
                Err(BeehiivError::InvalidArgument(_))
            ));
            assert!(matches!(
                beehiiv(Some("p")).posts().create(json!({})).await,
                Err(BeehiivError::InvalidArgument(_))
            ));
            match beehiiv(Some("p"))
                .subscriptions()
                .create(json!({ "email": "x" }))
                .await
            {
                Err(BeehiivError::Api {
                    status, message, ..
                }) => {
                    assert_eq!((status, message.as_str()), (400, "Invalid email"));
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
