//! Modelo semántico de diagramas del motor de dibujo propio.
//!
//! Guarda el **significado** (nodos, aristas, grupos, tipo de diagrama) además de la geometría,
//! para poder exportar a Mermaid/draw.io/Excalidraw e importar desde ellos.

use crate::id::{EdgeId, NodeId};
use serde::{Deserialize, Serialize};

/// Tipo de diagrama: decide a qué sintaxis de Mermaid se puede exportar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DiagramKind {
    /// Dibujo libre: se exporta como SVG.
    #[default]
    Freeform,
    Flowchart,
    Sequence,
    State,
    Class,
    Gantt,
}

/// Escena completa.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub kind: DiagramKind,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

/// Forma de un nodo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    #[default]
    Rect,
    RoundRect,
    Ellipse,
    Diamond,
    Text,
    Freehand,
}

/// Nodo con geometría y etiqueta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub shape: Shape,
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Grupo o contenedor (subgrafo), si lo hay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<NodeId>,
}

/// Arista entre nodos, con paso de animación opcional (pulsos por pasos).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub id: EdgeId,
    pub from: NodeId,
    pub to: NodeId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Orden en la animación de pulsos (`None` = sin animar).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<u32>,
}
