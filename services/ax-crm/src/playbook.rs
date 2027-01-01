// 플레이북 따라 하기 진도를 로그인 계정에 저장한다. 바뀐 사례만 받는다.
use std::collections::HashMap;

use axum::{extract::State, Json};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    auth::Actor,
    problem::{problem, ApiResult, Body},
    App,
};

#[derive(Deserialize)]
pub struct Patch {
    cases: HashMap<String, Vec<u8>>,
}

// 사례 ID 를 키로 쓰므로 camel 변환 없이 그대로 돌려준다.
pub async fn get(State(a): State<App>, actor: Actor) -> ApiResult<Json<Value>> {
    let row: Option<Value> = sqlx::query_scalar("select progress from crm.playbook_progress where user_sub = $1")
        .bind(&actor.actor_id)
        .fetch_optional(&a.pool)
        .await?;
    Ok(Json(json!({ "progress": row.unwrap_or_else(|| json!({})) })))
}

pub async fn patch(State(a): State<App>, actor: Actor, Body(req): Body<Patch>) -> ApiResult<Json<Value>> {
    if !valid(&req.cases) {
        return Err(problem(400, "Invalid playbook progress"));
    }
    let row: Value = sqlx::query_scalar("insert into crm.playbook_progress as t (user_sub, progress) values ($1, (select coalesce(jsonb_object_agg(key, value), '{}'::jsonb) from jsonb_each($2::jsonb) where value <> '[]'::jsonb)) on conflict (user_sub) do update set progress = (select coalesce(jsonb_object_agg(key, value), '{}'::jsonb) from jsonb_each(t.progress || $2::jsonb) where value <> '[]'::jsonb), updated_at = now() returning progress")
        .bind(&actor.actor_id)
        .bind(json!(req.cases))
        .fetch_one(&a.pool)
        .await?;
    Ok(Json(json!({ "progress": row })))
}

/// 사례 ID와 항목 번호만 받는다.
fn valid(cases: &HashMap<String, Vec<u8>>) -> bool {
    cases.len() <= 500
        && cases.iter().all(|(id, items)| {
            (1..=20).contains(&id.len())
                && id.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
                && items.len() <= 100
                && items.iter().all(|i| *i < 100)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_ids_and_items() {
        let one = |id: &str, item: u8| HashMap::from([(id.to_string(), vec![item])]);
        assert!(valid(&one("CRM-V01", 0)));
        assert!(!valid(&one("pb'; --", 0)));
        assert!(!valid(&one("CRM-V01", 100)));
    }
}
