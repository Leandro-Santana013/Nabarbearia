use super::{
    appointment_json, authenticate, idempotency_key, parse_input_utc, require_admin,
    require_mutation, require_super_admin, required_text, utc_text, valid_id,
};
use crate::{
    AppState, appointments,
    db::insert_audit,
    error::{ApiResult, AppError},
    models::{CorrectionRequest, DateRangeQuery, MessageResponse, ServiceResponse},
};
use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
};
use chrono::{Duration as ChronoDuration, Utc};
use rusqlite::{TransactionBehavior, params};
use std::collections::HashSet;

pub(super) async fn services(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<ServiceResponse>>> {
    let context = authenticate(&state, &headers).await?;
    require_admin(&context)?;
    let business = context.user.business_id;
    let result = state.db.with_conn(move |connection| -> Result<_, AppError> {
        let mut statement = connection.prepare("SELECT id,name,description,category,price_cents,duration_minutes,active FROM services WHERE business_id=?1 ORDER BY category,name")?;
        let items = statement.query_map(params![business], |row| Ok(ServiceResponse { id:row.get(0)?,name:row.get(1)?,description:row.get(2)?,category:row.get(3)?,price_cents:row.get(4)?,duration_minutes:row.get(5)?,active:row.get::<_,i64>(6)? != 0 }))?.collect::<Result<Vec<_>,_>>()?;
        Ok(items)
    }).await?;
    Ok(Json(result))
}

/// Limite do intervalo financeiro (10 anos), o bastante para qualquer consulta
/// histórica sem permitir varreduras sem fim.
const MAX_SUMMARY_DAYS: i64 = 3660;

pub(super) async fn summary(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<DateRangeQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let context = authenticate(&state, &headers).await?;
    require_admin(&context)?;
    let from = query.from.as_deref().map(parse_input_utc).transpose()?;
    let to = query.to.as_deref().map(parse_input_utc).transpose()?;
    let (Some(from), Some(to)) = (from, to) else {
        return Err(AppError::bad_request(
            "INVALID_RANGE",
            "Selecione um período válido de até 10 anos.",
        ));
    };
    if to <= from || to - from > ChronoDuration::days(MAX_SUMMARY_DAYS) {
        // Dia, mês, período personalizado e filtros rápidos usam o mesmo intervalo
        // [from, to): o último dia é incluído inteiro porque `to` é o início do dia seguinte.
        return Err(AppError::bad_request(
            "INVALID_RANGE",
            "Selecione um período válido de até 10 anos.",
        ));
    }
    let result = if context.user.is_super_admin() {
        crate::commissions::owner_summary(&state.db, context.user, from, to).await?
    } else {
        crate::commissions::admin_summary(&state.db, context.user, from, to).await?
    };
    Ok(Json(result))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PayoutRequest {
    barber_user_id: String,
    expected_amount_cents: i64,
}
pub(super) async fn payout(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<PayoutRequest>,
) -> ApiResult<(StatusCode, Json<serde_json::Value>)> {
    let context = authenticate(&state, &headers).await?;
    require_mutation(&state, &headers, &context)?;
    require_super_admin(&context)?;
    let barber = valid_id(&request.barber_user_id)?;
    let key = idempotency_key(&headers)?;
    let result = crate::commissions::record_payout(
        &state.db,
        context.user,
        crate::commissions::Payout {
            barber_id: barber,
            expected_amount_cents: request.expected_amount_cents,
            idempotency_key: key,
        },
    )
    .await?;
    Ok((StatusCode::CREATED, Json(result)))
}

pub(super) async fn enable_hybrid(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<MessageResponse>> {
    let context = authenticate(&state, &headers).await?;
    require_mutation(&state, &headers, &context)?;
    require_admin(&context)?;
    let business = context.user.business_id;
    let actor = context.user.id;
    state.db.with_conn(move |connection|->Result<_,AppError>{let tx=connection.transaction_with_behavior(TransactionBehavior::Immediate)?;let now=utc_text(Utc::now());
        tx.execute("INSERT OR IGNORE INTO user_roles(business_id,user_id,role,created_at_utc) VALUES (?1,?2,'barber',?3)",params![business,actor,now])?;
        tx.execute("INSERT INTO barber_profiles(business_id,user_id,active,created_at_utc,updated_at_utc) VALUES (?1,?2,1,?3,?3) ON CONFLICT(business_id,user_id) DO UPDATE SET active=1,updated_at_utc=excluded.updated_at_utc",params![business,actor,now])?;
        insert_audit(&tx,&business,Some(&actor),"owner.hybrid_enabled","user",&actor,"{}")?;tx.commit()?;Ok(())}).await?;
    Ok(Json(MessageResponse {
        message: "Agenda pessoal ativada",
    }))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BarberEdit {
    display_name: String,
    photo_url: Option<String>,
    active: bool,
}
pub(super) async fn edit_barber(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<BarberEdit>,
) -> ApiResult<Json<MessageResponse>> {
    let context = authenticate(&state, &headers).await?;
    require_mutation(&state, &headers, &context)?;
    require_admin(&context)?;
    let barber = valid_id(&id)?;
    let name = required_text(
        &request.display_name,
        2,
        120,
        "INVALID_NAME",
        "Nome inválido",
    )?;
    let photo = request.photo_url.filter(|p| !p.trim().is_empty());
    if photo
        .as_ref()
        .is_some_and(|p| p.len() > 1000 || !p.starts_with("https://"))
    {
        return Err(AppError::bad_request(
            "INVALID_PHOTO_URL",
            "A foto deve usar HTTPS.",
        ));
    }
    let business = context.user.business_id;
    let actor = context.user.id;
    state.db.with_conn(move |connection|->Result<_,AppError>{let tx=connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed=tx.execute("UPDATE barber_profiles SET photo_url=?1,active=?2,updated_at_utc=?3 WHERE business_id=?4 AND user_id=?5",params![photo,request.active,utc_text(Utc::now()),business,barber])?;
        if changed!=1 {return Err(AppError::not_found("BARBER_NOT_FOUND","Profissional não encontrado."));}
        tx.execute("UPDATE users SET display_name=?1,updated_at_utc=?2 WHERE business_id=?3 AND id=?4",params![name,utc_text(Utc::now()),business,barber])?;
        insert_audit(&tx,&business,Some(&actor),"barber.updated","user",&barber,"{}")?;tx.commit()?;Ok(())}).await?;
    Ok(Json(MessageResponse {
        message: "Profissional atualizado",
    }))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AgendaChange {
    id: String,
    starts_at: Option<String>,
    barber_user_id: Option<String>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BulkRequest {
    action: String,
    changes: Vec<AgendaChange>,
}
pub(super) async fn bulk_agenda(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<BulkRequest>,
) -> ApiResult<Json<MessageResponse>> {
    let context = authenticate(&state, &headers).await?;
    require_mutation(&state, &headers, &context)?;
    require_admin(&context)?;
    if !["cancel", "move"].contains(&request.action.as_str())
        || request.changes.is_empty()
        || request.changes.len() > 100
    {
        return Err(AppError::bad_request(
            "INVALID_BATCH",
            "Selecione de 1 a 100 agendamentos.",
        ));
    }
    let mut seen = HashSet::new();
    for change in &request.changes {
        valid_id(&change.id)?;
        if !seen.insert(change.id.clone()) {
            return Err(AppError::bad_request(
                "INVALID_BATCH",
                "Agendamento repetido.",
            ));
        }
    }
    let action = if request.action == "cancel" {
        appointments::BatchAction::Cancel
    } else {
        appointments::BatchAction::Move
    };
    let changes = request
        .changes
        .into_iter()
        .map(|change| {
            let starts_at = if matches!(action, appointments::BatchAction::Move) {
                change
                    .starts_at
                    .as_deref()
                    .map(parse_input_utc)
                    .transpose()?
            } else {
                None
            };
            let barber_id = if matches!(action, appointments::BatchAction::Move) {
                change.barber_user_id.as_deref().map(valid_id).transpose()?
            } else {
                None
            };
            Ok(appointments::AgendaChange {
                id: change.id,
                starts_at,
                barber_id,
            })
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    appointments::change_agenda(&state.db, context.user, action, changes).await?;
    Ok(Json(MessageResponse {
        message: "Agenda atualizada",
    }))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AppointmentEdit {
    service_id: String,
    barber_user_id: String,
    starts_at: String,
}

pub(super) async fn edit_appointment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<AppointmentEdit>,
) -> ApiResult<Json<serde_json::Value>> {
    let context = authenticate(&state, &headers).await?;
    let hide_financials = context.user.is_admin() && !context.user.is_super_admin();
    require_mutation(&state, &headers, &context)?;
    require_admin(&context)?;
    let appointment_id = valid_id(&id)?;
    let service_id = valid_id(&request.service_id)?;
    let barber_id = valid_id(&request.barber_user_id)?;
    let starts_at = parse_input_utc(&request.starts_at)?;
    let updated = appointments::edit_appointment(
        &state.db,
        context.user,
        appointment_id,
        appointments::AppointmentEdit {
            service_id,
            barber_id,
            starts_at,
        },
    )
    .await?;
    Ok(Json(appointment_json(updated, hide_financials)?))
}

/// Corrige serviços, valores e pagamento de um atendimento concluído e devolve
/// o fechamento atualizado com o histórico. Não conclui de novo nem cria atendimento.
pub(super) async fn correct_appointment(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<CorrectionRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let context = authenticate(&state, &headers).await?;
    require_mutation(&state, &headers, &context)?;
    require_super_admin(&context)?;
    let appointment_id = valid_id(&id)?;
    let lines = request
        .lines
        .into_iter()
        .map(|line| {
            Ok(appointments::CorrectionLine {
                service_id: valid_id(&line.service_id)?,
                price_cents: line.price_cents,
            })
        })
        .collect::<Result<Vec<_>, AppError>>()?;
    appointments::correct_closing(
        &state.db,
        context.user.clone(),
        appointment_id.clone(),
        appointments::Correction {
            lines,
            payment_method: request.payment_method,
            reason: request.reason,
            expected_version: request.expected_version,
        },
    )
    .await?;
    let summary = appointments::checkout_summary(&state.db, context.user, appointment_id).await?;
    Ok(Json(
        serde_json::to_value(summary).map_err(|_| AppError::Internal)?,
    ))
}

#[cfg(test)]
mod tests {
    use crate::handlers::{
        router,
        tests::{cookie, request_json, test_state},
    };
    use axum::http::StatusCode;
    use serde_json::{Value, json};

    const PASSWORD: &str = "TestPassword123!";
    const BOOTSTRAP: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    async fn owner_fixture() -> (axum::Router, String, Value) {
        let state = test_state();
        let app = router(state);
        let (_, headers, owner) = request_json(
            &app,
            "POST",
            "/api/v1/setup/owner",
            json!({
                "business_name": "Owner Test",
                "timezone": "America/Sao_Paulo",
                "email": "owner@owner.test",
                "password": PASSWORD,
                "display_name": "Proprietario"
            }),
            None,
            None,
            Some(BOOTSTRAP),
        )
        .await;
        (app, cookie(&headers), owner)
    }

    #[tokio::test]
    async fn owner_summary_rejects_missing_inverted_and_oversized_date_ranges() {
        let (app, owner_cookie, _) = owner_fixture().await;

        let (status_missing, _, body_missing) = request_json(
            &app,
            "GET",
            "/api/v1/admin/summary",
            Value::Null,
            Some(&owner_cookie),
            None,
            None,
        )
        .await;
        assert_eq!(status_missing, StatusCode::BAD_REQUEST);
        assert_eq!(body_missing["code"], "INVALID_RANGE");

        let (status_inverted, _, body_inverted) = request_json(
            &app,
            "GET",
            "/api/v1/admin/summary?from=2026-10-10T00:00:00Z&to=2026-10-09T00:00:00Z",
            Value::Null,
            Some(&owner_cookie),
            None,
            None,
        )
        .await;
        assert_eq!(status_inverted, StatusCode::BAD_REQUEST);
        assert_eq!(body_inverted["code"], "INVALID_RANGE");

        let (status_oversized, _, body_oversized) = request_json(
            &app,
            "GET",
            "/api/v1/admin/summary?from=2010-01-01T00:00:00Z&to=2026-01-01T00:00:00Z",
            Value::Null,
            Some(&owner_cookie),
            None,
            None,
        )
        .await;
        assert_eq!(status_oversized, StatusCode::BAD_REQUEST);
        assert_eq!(body_oversized["code"], "INVALID_RANGE");
    }

    #[tokio::test]
    async fn owner_services_requires_admin_and_returns_business_catalog() {
        let (app, owner_cookie, _) = owner_fixture().await;

        let (unauth_status, _, _) = request_json(
            &app,
            "GET",
            "/api/v1/admin/services",
            Value::Null,
            None,
            None,
            None,
        )
        .await;
        assert_eq!(unauth_status, StatusCode::UNAUTHORIZED);

        let (ok_status, _, body) = request_json(
            &app,
            "GET",
            "/api/v1/admin/services",
            Value::Null,
            Some(&owner_cookie),
            None,
            None,
        )
        .await;
        assert_eq!(ok_status, StatusCode::OK);
        assert!(body.is_array());
    }

    #[tokio::test]
    async fn owner_edit_barber_validates_photo_url_and_not_found_and_updates_existing_barber() {
        let (app, owner_cookie, owner) = owner_fixture().await;
        let csrf = owner["csrf_token"].as_str();

        let (create_status, _, created) = request_json(
            &app,
            "POST",
            "/api/v1/admin/barbers",
            json!({
                "email": "barber@owner.test",
                "password": PASSWORD,
                "display_name": "Barbeiro Inicial"
            }),
            Some(&owner_cookie),
            csrf,
            None,
        )
        .await;
        assert_eq!(create_status, StatusCode::CREATED);
        let barber_id = created["id"].as_str().unwrap();

        let (bad_photo_status, _, bad_photo_body) = request_json(
            &app,
            "PUT",
            &format!("/api/v1/admin/barbers/{barber_id}"),
            json!({
                "display_name": "Barbeiro Atualizado",
                "photo_url": "http://insecure.test/photo.jpg",
                "active": true
            }),
            Some(&owner_cookie),
            csrf,
            None,
        )
        .await;
        assert_eq!(bad_photo_status, StatusCode::BAD_REQUEST);
        assert_eq!(bad_photo_body["code"], "INVALID_PHOTO_URL");

        let (not_found_status, _, not_found_body) = request_json(
            &app,
            "PUT",
            "/api/v1/admin/barbers/00000000-0000-0000-0000-000000000000",
            json!({
                "display_name": "Barbeiro Inexistente",
                "photo_url": "https://cdn.example.test/photo.jpg",
                "active": true
            }),
            Some(&owner_cookie),
            csrf,
            None,
        )
        .await;
        assert_eq!(not_found_status, StatusCode::NOT_FOUND);
        assert_eq!(not_found_body["code"], "BARBER_NOT_FOUND");

        let (ok_status, _, _) = request_json(
            &app,
            "PUT",
            &format!("/api/v1/admin/barbers/{barber_id}"),
            json!({
                "display_name": "Barbeiro Atualizado",
                "photo_url": "https://cdn.example.test/photo.jpg",
                "active": false
            }),
            Some(&owner_cookie),
            csrf,
            None,
        )
        .await;
        assert_eq!(ok_status, StatusCode::OK);
    }
}
