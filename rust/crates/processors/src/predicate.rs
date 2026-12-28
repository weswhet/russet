//! NSPredicate evaluation through [moof](https://github.com/keeleysam/moof).
use super::Result;
use moof::foundation::{Date, NSPredicate, ReleaseRequest, Value as Object, Variables};
use plist::{Dictionary, Value};

fn object(value: &Value) -> Result<Object> {
    Ok(match value {
        Value::Null => Object::Null,
        Value::Boolean(b) => Object::Bool(*b),
        Value::Integer(i) => match i.as_signed() {
            Some(n) => Object::Int(n),
            None => Object::Real(i.as_unsigned().ok_or("Invalid integer")? as f64),
        },
        Value::Real(n) => Object::Real(*n),
        Value::String(s) => Object::String(s.clone()),
        Value::Data(bytes) => Object::Data(bytes.clone()),
        Value::Date(d) => {
            Object::Date(Date::from_rfc3339(&d.to_xml_format()).ok_or("Date out of range")?)
        }
        Value::Array(values) => Object::Array(values.iter().map(object).collect::<Result<_>>()?),
        Value::Dictionary(values) => dictionary(values)?,
        _ => return Err("Unsupported value in predicate environment".into()),
    })
}

fn dictionary(values: &Dictionary) -> Result<Object> {
    Ok(Object::Dictionary(
        values
            .iter()
            .map(|(k, v)| Ok((k.clone(), object(v)?)))
            .collect::<Result<_>>()?,
    ))
}

pub(super) fn evaluate(source: &str, env: &Dictionary) -> Result<bool> {
    NSPredicate::predicate_with_format(source, &[], &ReleaseRequest::LatestStable)
        .map_err(|e| e.to_string())?
        .evaluate_with_object(&dictionary(env)?, &Variables::new())
        .map_err(|e| e.to_string())
}
