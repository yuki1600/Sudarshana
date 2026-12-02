//! POST /api/chart: the chart itself, as the engines read it (server/service.py `_raw` and `build_chart`): the build, the
//! outer grahas, and the nakshatra correction of a tropical chart read with sidereal nakshatras (api/ctx.rs).

use serde_json::Value;

use super::{body, Request};
use crate::error::Result;

pub fn chart(req: &Request) -> Result<Value> {
    Ok(Value::Object(super::ctx::from_body(&body(req)?)?.chart_json()))
}
