//! Page "Zustellung" (card FBE7AD78, package 1), against the running program: after a send the administration tells
//! how many mails were handed over to the outgoing server, which addresses were refused and why, and what to do.

use super::*;

#[tokio::test]
async fn delivery_page_tells_what_was_handed_over_and_why_the_rest_did_not_arrive() {
    let smtp = teils_ablehnender_smtp().await;
    let report_to = unique("zustellung");
    let app = start_with(
        None,
        Some(smtp),
        &[
            ("NEWSLETTER_SEND_PER_MINUTE", "0"),
            ("NEWSLETTER_REPORT_TO", &report_to),
        ],
    )
    .await;
    let w = app.verwalter(&["Verwaltung"]).await;

    // Before the first send there is nothing to choose from.
    let (s, d) = app.v_get(&w, "delivery").await;
    assert_eq!(s, 200, "{d}");
    assert_eq!(d["sends"], json!([]), "{d}");
    assert!(d["selected"].is_null(), "{d}");

    let good = unique("leser");
    let gone = unique("unbekannt");
    app.kontakt(&good, "subscribed").await;
    app.kontakt(&gone, "subscribed").await;
    let id = app.newsletter("Dezember-Brief");
    app.store
        .approve_campaign(id.parse().unwrap(), chrono::Utc::now())
        .await
        .unwrap();
    // The feedback mail arrives once the send is done.
    let mail = app
        .mail_id(&report_to, "Versand abgeschlossen: Dezember-Brief")
        .await;
    let text = app.mail_text(&mail).await;
    assert!(
        text.contains("An den Postausgang übergeben: 1 von 2"),
        "{text}"
    );
    assert!(
        text.contains("Zustellung"),
        "the mail points to the page: {text}"
    );

    let (s, d) = app.v_get(&w, "delivery").await;
    assert_eq!(s, 200, "{d}");
    assert_eq!(d["sends"][0]["subject"], "Dezember-Brief", "{d}");
    assert_eq!(d["sends"][0]["id"].as_u64().unwrap().to_string(), id);
    let sel = &d["selected"];
    assert_eq!(sel["subject"], "Dezember-Brief", "{d}");
    let sum = &sel["summary"];
    assert_eq!(
        (
            &sum["total"],
            &sum["handed_over"],
            &sum["not_arrived"],
            &sum["unclear"]
        ),
        (&json!(2), &json!(1), &json!(1), &json!(0)),
        "{d}"
    );
    let group = &sum["groups"][0];
    assert_eq!(group["key"], "mailbox_missing", "{d}");
    assert_eq!(group["heading"], "Postfach gibt es nicht");
    assert!(
        group["todo"]
            .as_str()
            .unwrap()
            .contains("auf der Website neu an"),
        "{d}"
    );
    assert_eq!(group["addresses"], json!([gone]), "{d}");
    // The server text of the refusal never reaches the page.
    let all = d.to_string();
    for raw in ["550", "5.1.1", "Recipient address rejected", "SMTP"] {
        assert!(!all.contains(raw), "„{raw}“ in {all}");
    }

    // The same page by the number of the send; a send that does not exist is not found.
    let (s, by_id) = app.v_get(&w, &format!("delivery?campaign={id}")).await;
    assert_eq!(s, 200, "{by_id}");
    assert_eq!(by_id["selected"]["summary"], *sum);
    let (s, _) = app.v_get(&w, "delivery?campaign=999999").await;
    assert_eq!(s, 404);
}

#[tokio::test]
async fn delivery_page_needs_the_right_to_read_sends() {
    let app = start().await;
    let nobody = app.verwalter(&[]).await;
    let (s, _) = app.v_get(&nobody, "delivery").await;
    assert_eq!(s, 403);
}
