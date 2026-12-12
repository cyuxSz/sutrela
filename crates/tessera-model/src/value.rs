//! Valores tipados para frontmatter y bases de datos.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// Valor de una propiedad (subconjunto de YAML con tipos útiles para vistas).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Value>),
    Map(IndexMap<String, Value>),
}

/// Tipo declarado de una propiedad en un esquema de base de datos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PropertyType {
    Text,
    Number,
    Checkbox,
    Date,
    Select {
        options: Vec<String>,
    },
    MultiSelect {
        options: Vec<String>,
    },
    /// Enlace a otra nota de la bóveda.
    Relation,
    Url,
}

/// Una propiedad con nombre y tipo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Property {
    pub name: String,
    #[serde(flatten)]
    pub ty: PropertyType,
}

/// Esquema de una base de datos (carpeta de notas con frontmatter).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Schema {
    pub properties: Vec<Property>,
}
