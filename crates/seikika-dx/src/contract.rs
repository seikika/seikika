//! The tables' schema contract, built into the binary: a client's level is the newest migration
//! of the contract it was built with (docs/design/schema-contracts.md).

use seikika_store::schema_contract::Contract;
use std::path::Path;

const FILE: &str = include_str!("../contract/schema-contract.yaml");
const MIGRATIONS: &[(&str, &[u8])] = &[(
    "migrations/0001_v1.sql",
    include_bytes!("../contract/migrations/0001_v1.sql"),
)];

fn problems(p: Vec<seikika_store::schema_contract::Problem>) -> String {
    p.iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

/// The contract this binary was built with.
pub fn builtin() -> Contract {
    Contract::load(FILE, |path| {
        MIGRATIONS
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| bytes.to_vec())
            .ok_or_else(|| format!("{path} is not built in"))
    })
    .unwrap_or_else(|p| panic!("the built-in contract: {}", problems(p)))
}

/// A contract file and its migrations from disk: to test a newer contract with this binary.
pub fn from_file(file: &Path) -> Result<Contract, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let dir = file.parent().unwrap_or(Path::new("."));
    let contract = Contract::load(&text, |p| {
        std::fs::read(dir.join(p)).map_err(|e| format!("{p}: {e}"))
    })
    .map_err(|p| format!("{}: {}", file.display(), problems(p)))?;
    let builtin = builtin();
    if contract.name != builtin.name || contract.schema != builtin.schema {
        return Err(format!(
            "{} is contract {} in {}, not this binary's {} in {}",
            file.display(),
            contract.name,
            contract.schema,
            builtin.name,
            builtin.schema
        ));
    }
    Ok(contract)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_builtin_contract_loads_and_matches_the_file_beside_it() {
        let c = super::builtin();
        assert_eq!(
            (c.name.as_str(), c.schema.as_str()),
            ("seikika-dx", "custom")
        );
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("contract");
        let on_disk = super::from_file(&dir.join("schema-contract.yaml")).unwrap();
        assert_eq!(
            on_disk, c,
            "every migration file must be listed in MIGRATIONS"
        );
    }
}
