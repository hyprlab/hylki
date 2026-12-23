//! Moving mail into another account: only between accounts that both allow
//! moves, and only into a folder that is shared.

use super::*;

/// Ada's account and Bo's, each with what it allows.
fn both_may(ada: &[AssistantCap], bo: &[AssistantCap]) -> AssistantPolicy {
    let mut policy = ada_may(ada);
    let grant = policy.grant_mut(BO);
    grant.on = true;
    for cap in AssistantCap::ALL {
        grant.set_switch(cap, bo.contains(&cap));
    }
    policy
}

const MOVING: &[AssistantCap] = &[AssistantCap::List, AssistantCap::Move];

#[tokio::test]
async fn mail_moves_across_when_both_accounts_allow_it() {
    let mut s = Session::start(both_may(MOVING, MOVING), Err("none".into())).await;
    let ids = [id_of(BO, "INBOX", 9), id_of(ADA, "INBOX", 5)];
    let moved = s
        .call(
            "move_messages",
            json!({"ids":ids,"folder":"Work/Saved","account":"Ada@Example.org"}),
        )
        .await;
    assert_eq!(data(&moved)["changed"], json!(ids), "{moved}");
    // It is not there yet, and the agent is told so.
    assert!(moved.to_string().contains("on its way"), "{moved}");
    let saw = s.saw.lock().unwrap();
    assert_eq!(saw.across, [(1, "Work/Saved".to_string())]);
}

#[tokio::test]
async fn either_account_can_keep_mail_from_moving_across() {
    let id = id_of(BO, "INBOX", 9);
    let args = json!({"ids":[id],"folder":"Work/Saved","account":ADA});
    // The one it goes to does not take part.
    let mut s = Session::start(both_may(&[AssistantCap::List], MOVING), Err("none".into())).await;
    let moved = s.call("move_messages", args.clone()).await;
    assert!(
        refused(&moved) && moved.to_string().contains("move and archive"),
        "{moved}"
    );
    // The one it is in does not.
    let mut s2 = Session::start(both_may(MOVING, &[AssistantCap::List]), Err("none".into())).await;
    let moved = s2.call("move_messages", args.clone()).await;
    assert_eq!(data(&moved)["changed"], json!([]), "{moved}");
    assert!(moved.to_string().contains("move and archive"), "{moved}");
    // One not shared at all does not exist, whichever end it is.
    let mut s3 = Session::start(ada_may(MOVING), Err("none".into())).await;
    let moved = s3.call("move_messages", args).await;
    assert_eq!(data(&moved)["changed"], json!([]), "{moved}");
    let moved = s3
        .call(
            "move_messages",
            json!({"ids":[id_of(ADA,"INBOX",5)],"folder":"inbox","account":BO}),
        )
        .await;
    assert!(refused(&moved), "{moved}");
    for s in [&s, &s2, &s3] {
        assert!(s.saw.lock().unwrap().organized.is_empty());
    }
}

#[tokio::test]
async fn mail_does_not_move_across_into_a_folder_kept_back() {
    let mut policy = both_may(MOVING, MOVING);
    policy
        .grant_mut(ADA)
        .folders
        .insert("Private".into(), false);
    let mut s = Session::start(policy, Err("none".into())).await;
    // Trash is kept back until it is allowed, and "Saved" names two folders.
    for folder in ["Private", "Bin", "Saved", "nowhere", "starred"] {
        let moved = s
            .call(
                "move_messages",
                json!({"ids":[id_of(BO,"INBOX",9)],"folder":folder,"account":ADA}),
            )
            .await;
        assert!(refused(&moved), "{folder}: {moved}");
    }
    assert!(s.saw.lock().unwrap().organized.is_empty());
}

#[tokio::test]
async fn without_an_account_mail_stays_in_its_own() {
    let mut s = Session::start(both_may(MOVING, MOVING), Err("none".into())).await;
    for args in [
        json!({"ids":[id_of(ADA,"INBOX",5)],"folder":"Private"}),
        json!({"ids":[id_of(ADA,"INBOX",5)],"folder":"Private","account":" "}),
    ] {
        let moved = s.call("move_messages", args).await;
        assert_ne!(moved["isError"], true, "{moved}");
    }
    let saw = s.saw.lock().unwrap();
    assert_eq!(saw.organized.len(), 2);
    assert!(saw.across.is_empty());
}
