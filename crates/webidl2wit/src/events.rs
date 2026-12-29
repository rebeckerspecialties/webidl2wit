use std::collections::{BTreeMap, HashSet};

use anyhow::{bail, ensure, Result};
use wit_encoder::{Interface, InterfaceItem, ResourceFuncKind, Type, TypeDefKind};

/// Select an EventHandler attribute on the declaring resource (or singleton
/// for `None`). Names are generated WIT names without '%' escapes. The payload
/// must be a record or enum from the input. This describes the wire type,
/// not how a host captures, queues or cancels events.
#[derive(Clone, Copy, Debug)]
pub struct EventMapping<'a> {
    pub resource: Option<&'a str>,
    pub attribute: &'a str,
    pub payload: &'a str,
}

pub(super) fn apply(interface: &mut Interface, mappings: &[EventMapping<'_>]) -> Result<()> {
    if mappings.is_empty() {
        return Ok(());
    }

    let payloads: HashSet<_> = interface
        .items()
        .iter()
        .filter_map(|item| match item {
            InterfaceItem::TypeDef(def)
                if matches!(def.kind(), TypeDefKind::Record(_) | TypeDefKind::Enum(_)) =>
            {
                Some(def.name().raw_name())
            }
            _ => None,
        })
        .collect();
    let mut targets = BTreeMap::new();
    let mut matched = vec![false; mappings.len()];
    for (index, m) in mappings.iter().enumerate() {
        ensure!(
            payloads.contains(m.payload),
            "expected an event record or enum named {}",
            m.payload
        );
        ensure!(
            targets
                .insert((m.resource, m.attribute), (index, m.payload))
                .is_none(),
            "duplicate event mapping for {m:?}"
        );
    }

    // Only EventHandler attributes lower to a bare stream, never async iterables.
    let mut bind =
        |resource: Option<&str>, name: &str, result: &Option<Type>| -> Result<Option<Type>> {
            if let Some(&(index, payload)) = targets.get(&(resource, name)) {
                if matched[index] {
                    bail!("ambiguous event mapping for {resource:?}.{name}");
                }
                matched[index] = true;
                ensure!(
                    matches!(result, Some(Type::Stream(None))),
                    "expected EventHandler for {resource:?}.{name}"
                );
                return Ok(Some(Type::stream(Some(Type::named(payload.to_owned())))));
            }
            Ok(None)
        };
    for item in interface.items_mut() {
        match item {
            InterfaceItem::Function(func) => {
                if let Some(result) = bind(None, func.name().raw_name(), func.result())? {
                    func.set_result(Some(result));
                }
            }
            InterfaceItem::TypeDef(def) => {
                let name = def.name().clone();
                if let TypeDefKind::Resource(resource) = def.kind_mut() {
                    for func in resource.funcs_mut() {
                        if let ResourceFuncKind::Method(op, _, result)
                        | ResourceFuncKind::Static(op, _, result) = func.kind()
                        {
                            if let Some(result) =
                                bind(Some(name.raw_name()), op.raw_name(), result)?
                            {
                                func.set_result(Some(result));
                            }
                        }
                    }
                }
            }
        }
    }
    for (key, (index, _)) in targets {
        ensure!(matched[index], "no matching EventHandler for {key:?}");
    }
    Ok(())
}
