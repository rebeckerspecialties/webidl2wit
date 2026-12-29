use std::collections::{BTreeMap, HashSet};

use anyhow::{bail, ensure, Context, Result};
use hashlink::LinkedHashMap;
use wit_encoder::{
    Field, Ident, Interface, InterfaceItem, ResourceFunc, ResourceFuncKind, Type, TypeDef,
    TypeDefKind,
};

/// Add a single `snapshot` method returning `<resource>-snapshot` without
/// replacing getters. Select direct readonly instance attributes in wire
/// order using unescaped WIT names. The host must implement the batched read.
/// Snapshots are only emitted on explicitly selected resources.
#[derive(Clone, Copy, Debug)]
pub struct SnapshotMapping<'a> {
    pub resource: &'a str,
    pub fields: &'a [&'a str],
}

// Keep the requested field order independent of WebIDL or partial declaration order.
pub(super) struct Snapshots(BTreeMap<Ident, LinkedHashMap<Ident, Option<Type>>>);

impl Snapshots {
    pub fn new(mappings: &[SnapshotMapping<'_>]) -> Result<Self> {
        let mut selections = BTreeMap::new();
        for m in mappings {
            ensure!(!m.fields.is_empty(), "empty snapshot for {}", m.resource);
            let mut fields = LinkedHashMap::new();
            for &name in m.fields {
                ensure!(
                    fields.insert(Ident::new(name.to_owned()), None).is_none(),
                    "duplicate snapshot field {name}"
                );
            }
            ensure!(
                selections
                    .insert(Ident::new(m.resource.to_owned()), fields)
                    .is_none(),
                "duplicate snapshot for {}",
                m.resource
            );
        }
        Ok(Self(selections))
    }

    // Inspect the WebIDL attribute itself. A no-argument operation can have
    // the same WIT signature as a getter but need not be a read.
    pub fn attribute(&mut self, resource: &Ident, name: &Ident, ty: &Type) -> Result<()> {
        if let Some(slot) = self
            .0
            .get_mut(resource)
            .and_then(|fields| fields.get_mut(name))
        {
            ensure!(
                slot.replace(ty.clone()).is_none(),
                "ambiguous snapshot attribute {resource}.{name}"
            );
        }
        Ok(())
    }

    pub fn apply(self, interface: &mut Interface) -> Result<()> {
        if self.0.is_empty() {
            return Ok(());
        }
        let enums: HashSet<_> = interface
            .items()
            .iter()
            .filter_map(|item| match item {
                InterfaceItem::TypeDef(def) if matches!(def.kind(), TypeDefKind::Enum(_)) => {
                    Some(def.name().clone())
                }
                _ => None,
            })
            .collect();

        for (resource, fields) in self.0 {
            let record = Ident::new(format!("{}-snapshot", resource.raw_name()));
            let mut selected = Vec::with_capacity(fields.len());
            for (name, ty) in fields {
                let ty =
                    ty.with_context(|| format!("expected readonly attribute {resource}.{name}"))?;
                ensure!(
                    fixed_size(&ty, &enums),
                    "expected scalar or enum attribute {resource}.{name}"
                );
                selected.push(Field::new(name, ty));
            }

            let mut target = None;
            for item in interface.items_mut() {
                match item {
                    InterfaceItem::Function(func) => {
                        ensure!(func.name() != &record, "name conflict: {record}")
                    }
                    InterfaceItem::TypeDef(def) => {
                        ensure!(def.name() != &record, "name conflict: {record}");
                        if def.name() == &resource {
                            let TypeDefKind::Resource(r) = def.kind_mut() else {
                                bail!("expected a snapshot resource named {resource}");
                            };
                            ensure!(target.replace(r).is_none(), "ambiguous resource {resource}");
                        }
                    }
                }
            }
            let target = target.with_context(|| format!("missing snapshot resource {resource}"))?;
            for func in target.funcs() {
                if let ResourceFuncKind::Method(name, ..) | ResourceFuncKind::Static(name, ..) =
                    func.kind()
                {
                    ensure!(
                        name.raw_name() != "snapshot",
                        "name conflict: {resource}.snapshot"
                    );
                }
            }
            let mut method = ResourceFunc::method("snapshot", false);
            method.set_result(Some(Type::named(record.clone())));
            target.func(method);
            interface.type_def(TypeDef::record(record, selected));
        }
        Ok(())
    }
}

fn fixed_size(ty: &Type, enums: &HashSet<Ident>) -> bool {
    match ty {
        Type::Bool
        | Type::U8
        | Type::U16
        | Type::U32
        | Type::U64
        | Type::S8
        | Type::S16
        | Type::S32
        | Type::S64
        | Type::F32
        | Type::F64
        | Type::Char => true,
        Type::Named(name) => enums.contains(name),
        Type::Option(inner) => fixed_size(inner, enums),
        _ => false,
    }
}
