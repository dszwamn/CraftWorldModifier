//! Discover numeric leaves only. Keep byte ranges in Rust, never in a request.
use super::{Field, Kind, Result};
use crate::xml_copy;
use roxmltree::{Document, Node};
use std::{collections::BTreeMap, ops::Range};

pub(super) struct Point {
    pub index: usize,
    pub id: String,
    pub field: Field,
    pub before: String,
    pub range: Range<usize>,
}

pub(super) type Index = BTreeMap<(usize, Field), Point>;

struct Parser<'a> {
    bytes: &'a [u8],
    bom: usize,
    points: Index,
}

impl Parser<'_> {
    fn add(
        &mut self,
        index: usize,
        id: &str,
        field: Field,
        value: &str,
        range: Range<usize>,
    ) -> Result<()> {
        let range = self.bom + range.start..self.bom + range.end;
        if id.is_empty()
            || id.len() > 512
            || self.bytes.get(range.clone()) != Some(value.as_bytes())
            || field.number(value).is_none()
        {
            return Ok(());
        }
        let point = Point {
            index,
            id: id.into(),
            field,
            before: value.into(),
            range,
        };
        if self.points.insert((index, field), point).is_some() {
            return Err(format!("{id} 有重复的倍率字段"));
        }
        Ok(())
    }

    fn attribute(
        &mut self,
        index: usize,
        id: &str,
        node: Node<'_, '_>,
        name: &str,
        field: Field,
    ) -> Result<()> {
        if let Some(attr) = node.attribute_node(name) {
            self.add(index, id, field, attr.value(), attr.range_value())?;
        }
        Ok(())
    }

    fn properties(&mut self, index: usize, id: &str, node: Node<'_, '_>, kind: Kind) -> Result<()> {
        let Some(attr) = node.attribute_node("properties") else {
            return Ok(());
        };
        let props = attr.value();
        let raw = attr.range_value();
        if self.bytes.get(self.bom + raw.start..self.bom + raw.end) != Some(props.as_bytes()) {
            return Ok(());
        }
        let fields = match kind {
            Kind::Resource => [("craft_time", Field::Craft), ("attack", Field::Weapon)],
            Kind::Item => {
                let tags = || props.split(',').map(str::trim);
                if !tags().any(|t| t == "magic")
                    || tags().filter(|t| *t == "magic_explosion").count() != 1
                    || crate::MAGIC_DEFS
                        .iter()
                        .any(|(def, _, _)| *def != "magic_explosion" && tags().any(|t| t == *def))
                {
                    return Ok(());
                }
                [
                    ("radius", Field::ExplosionRadius),
                    ("attack", Field::ExplosionAttack),
                ]
            }
            _ => return Err("属性来源不符".into()),
        };
        for (name, field) in fields {
            let mut cursor = raw.start;
            let mut hit = None;
            for part in props.split(',') {
                if let Some((key, text)) = part.split_once('=') {
                    if key.trim() == name {
                        if hit.is_some() {
                            return Err(format!("{id} 的 {name} 重复"));
                        }
                        let start = cursor + key.len() + 1 + text.len() - text.trim_start().len();
                        let value = text.trim();
                        hit = Some((value, start..start + value.len()));
                    }
                }
                cursor += part.len() + 1;
            }
            if let Some((value, range)) = hit {
                self.add(index, id, field, value, range)?;
            }
        }
        Ok(())
    }

    fn worker(&mut self, index: usize, id: &str, node: Node<'_, '_>) -> Result<()> {
        if !matches!(id, "worker" | "worker_female") || node.has_attribute("merge") {
            return Ok(());
        }
        let mut sections = node.children().filter(|n| n.has_tag_name("params"));
        let Some(params) = sections.next() else {
            return Ok(());
        };
        if sections.next().is_some()
            || !params
                .children()
                .any(|n| n.has_tag_name("ai") && n.attribute("value") == Some("worker"))
        {
            return Err(format!("{id} 的基础参数不明确"));
        }
        for child in params.children().filter(Node::is_element) {
            let field = match child.tag_name().name() {
                "walk_speed" => Field::Walk,
                "climbs_speed" => Field::Climb,
                "climbs_ladder_speed" => Field::Ladder,
                "capacity" => Field::Capacity,
                "attack" => Field::Unarmed,
                _ => continue,
            };
            if params
                .children()
                .filter(|n| n.tag_name() == child.tag_name())
                .count()
                != 1
            {
                return Err(format!("{id} 有同名基础参数"));
            }
            self.attribute(index, id, child, "value", field)?;
        }
        Ok(())
    }
}

pub(super) fn parse(kind: Kind, bytes: &[u8]) -> Result<Index> {
    let (bom, text) = xml_copy::view(bytes)?;
    let doc = Document::parse(&text).map_err(|e| e.to_string())?;
    let mut parser = Parser {
        bytes,
        bom,
        points: BTreeMap::new(),
    };
    let tag = match kind {
        Kind::Worker => "creature",
        Kind::World => "param",
        Kind::Block => "block",
        Kind::Resource => "resource",
        Kind::Item => "item",
    };
    let mut names = std::collections::BTreeSet::new();
    for (index, node) in doc
        .root_element()
        .children()
        .filter(|n| n.has_tag_name(tag) && n.tag_name().namespace().is_none())
        .enumerate()
    {
        let Some(id) = node.attribute("name").map(str::trim) else {
            continue;
        };
        match kind {
            Kind::Worker => {
                if matches!(id, "worker" | "worker_female") && !names.insert(id) {
                    return Err(format!("基础矮人定义重复 · {id}"));
                }
                parser.worker(index, id, node)?;
            }
            Kind::World => {
                let field = match id {
                    "SatietyDecrement" => Field::IdleHunger,
                    "SatietyDecrementRun" => Field::WorkHunger,
                    "RespawnWorkerTimeInterval" => Field::Respawn,
                    _ => continue,
                };
                if !names.insert(id) {
                    return Err(format!("世界参数重复 · {id}"));
                }
                parser.attribute(index, id, node, "value", field)?;
            }
            Kind::Block => {
                parser.attribute(index, id, node, "build", Field::Build)?;
                parser.attribute(index, id, node, "extract", Field::Dig)?;
            }
            Kind::Resource | Kind::Item => parser.properties(index, id, node, kind)?,
        }
    }
    Ok(parser.points)
}
