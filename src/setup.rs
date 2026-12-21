//! Phase `installer` de `setup.lua` : l'API `ttm` du format 2, jeu fermé.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
};

use mlua::{Error, Function, Lua, LuaString, Result, Table, Value, Variadic};

use crate::{
    archive::GamePath,
    deploy::Plan,
    lua::{eval, Runtime},
    manifest::{key_code, Kind, Manifest, OptionValue, OptionValues, FORMAT},
};

/// Clé du chiffrement XOR des `DUMMY*.DAT`.
const SETTINGS_KEY: &[u8; 32] = b"14F5FsyDFFUC4NVANPpYggyakreWkJfy";

/// Exécute `installer` pour le mod `index` du plan. Vrai si le script a aussi une
/// partie `demarrer`, qui revient au modloader.
pub fn install(
    plan: &RefCell<Plan>,
    index: usize,
    manifest: &Manifest,
    options: &OptionValues,
    present: &HashSet<String>,
) -> std::result::Result<bool, String> {
    let Some(source) = plan.borrow_mut().mod_file(index, "setup.lua")? else { return Ok(false) };
    if manifest.format < 2 {
        return Ok(false);
    }
    let run = |lua: &Lua| {
        lua.scope(|scope| {
            let host = Host { plan, index, format: manifest.format };
            let loaded = RefCell::new(HashMap::<String, Option<Value>>::new());
            let require = scope
                .create_function(move |lua, name: String| host.require(lua, &loaded, &name))?;
            lua.globals().set("require", require)?;

            let ttm = lua.create_table()?;
            ttm.set("format", manifest.format)?;
            ttm.set("format_hote", FORMAT)?;
            let this = lua.create_table()?;
            this.set("id", manifest.id.as_str())?;
            this.set("version", manifest.version.as_str())?;
            ttm.set("mod", this)?;
            ttm.set("options", option_table(lua, manifest, options)?)?;

            let format: Function = lua.globals().get::<Table>("string")?.get("format")?;
            ttm.set(
                "journal",
                scope.create_function(move |_, args: Variadic<Value>| {
                    let line: LuaString = format.call(args)?;
                    let line = format!("[{}] {}", manifest.id, line.to_string_lossy());
                    plan.borrow_mut().log.push(line);
                    Ok(())
                })?,
            )?;
            ttm.set(
                "donnees",
                scope.create_function(move |lua, name: String| {
                    let path = format!("donnees/{name}");
                    let bytes = plan.borrow_mut().mod_file(index, &path).map_err(Error::runtime)?;
                    lua.create_string(bytes.ok_or_else(|| missing(&path))?)
                })?,
            )?;
            ttm.set(
                "mod_present",
                scope.create_function(move |_, id: String| Ok(present.contains(&id)))?,
            )?;

            let files = lua.create_table()?;
            files.set(
                "origine",
                scope.create_function(move |lua, path: String| {
                    let bytes = plan.borrow().origin(&host.path(&path)?).map_err(Error::runtime)?;
                    bytes.map(|bytes| lua.create_string(bytes)).transpose()
                })?,
            )?;
            files.set(
                "lire",
                scope.create_function(move |lua, path: String| {
                    let bytes = host.current(&host.path(&path)?)?;
                    bytes.map(|bytes| lua.create_string(bytes)).transpose()
                })?,
            )?;
            files.set(
                "ecrire",
                scope.create_function(move |_, (path, bytes): (String, LuaString)| {
                    let (path, bytes) = (host.path(&path)?, bytes.as_bytes().to_vec());
                    plan.borrow_mut().write(index, path, bytes).map_err(Error::runtime)
                })?,
            )?;
            files.set(
                "modifier",
                scope.create_function(move |lua, (path, change): (String, Function)| {
                    host.edit(&path, |bytes| {
                        let new: LuaString = change.call(lua.create_string(bytes)?)?;
                        Ok(new.as_bytes().to_vec())
                    })
                })?,
            )?;
            ttm.set("fichiers", files)?;

            let scripts = lua.create_table()?;
            scripts.set(
                "ajouter",
                scope.create_function(move |_, (path, code): (String, LuaString)| {
                    if !path.to_uppercase().ends_with(".LUA") {
                        return Err(Error::runtime(format!("{path} : .LUA ?")));
                    }
                    host.edit(&path, |bytes| Ok(append(bytes, &code.as_bytes())))
                })?,
            )?;
            ttm.set("lua", scripts)?;

            let settings = lua.create_table()?;
            settings.set(
                "ajouter",
                scope.create_function(move |_, (name, code): (String, LuaString)| {
                    if !["DUMMYS", "DUMMYCM", "DUMMYCL"].contains(&name.as_str()) {
                        return Err(Error::runtime(format!("{name} : DUMMYS, DUMMYCM, DUMMYCL")));
                    }
                    host.edit(&format!("COMMON/SETTINGS/{name}.DAT"), |bytes| {
                        Ok(crypt(append(crypt(bytes), &code.as_bytes())))
                    })
                })?,
            )?;
            ttm.set("reglages", settings)?;

            let Value::Table(setup) = eval(lua, "=setup.lua", &source)? else {
                return Err(Error::runtime("setup.lua : return { … }"));
            };
            if let Some(install) = setup.get::<Option<Function>>("installer")? {
                install.call::<()>(ttm)?;
            }
            setup.contains_key("demarrer")
        })
    };
    Runtime::new().and_then(|runtime| runtime.limited(run)).map_err(|e| e.to_string())
}

#[derive(Clone, Copy)]
struct Host<'a, 'p> {
    plan: &'a RefCell<Plan<'p>>,
    index: usize,
    format: i64,
}

impl Host<'_, '_> {
    fn path(&self, path: &str) -> Result<GamePath> {
        GamePath::parse(path, self.format)
            .ok_or_else(|| Error::runtime(format!("{path} : chemin refusé")))
    }

    fn current(&self, path: &GamePath) -> Result<Option<Vec<u8>>> {
        self.plan.borrow_mut().current(path).map_err(Error::runtime)
    }

    fn edit(&self, path: &str, change: impl FnOnce(Vec<u8>) -> Result<Vec<u8>>) -> Result<()> {
        let path = self.path(path)?;
        let old = self.current(&path)?.ok_or_else(|| missing(&path.key))?;
        // Le plan n'est pas emprunté ici : `change` peut rappeler `ttm`.
        let new = change(old)?;
        self.plan.borrow_mut().edit(self.index, path, new);
        Ok(())
    }

    /// `require` limité au dossier `lua/` du mod.
    fn require(
        &self,
        lua: &Lua,
        loaded: &RefCell<HashMap<String, Option<Value>>>,
        name: &str,
    ) -> Result<Value> {
        match loaded.borrow().get(name) {
            Some(Some(value)) => return Ok(value.clone()),
            Some(None) => return Err(Error::runtime(format!("require(\"{name}\") : boucle"))),
            None => {}
        }
        let path = format!("lua/{}.lua", name.replace('.', "/"));
        let source = self.plan.borrow_mut().mod_file(self.index, &path).map_err(Error::runtime)?;
        let source = source.ok_or_else(|| missing(&path))?;
        loaded.borrow_mut().insert(name.to_owned(), None);
        let value = match eval(lua, &format!("={path}"), &source) {
            Ok(Value::Nil) => Value::Boolean(true),
            Ok(value) => value,
            Err(e) => {
                loaded.borrow_mut().remove(name);
                return Err(e);
            }
        };
        loaded.borrow_mut().insert(name.to_owned(), Some(value.clone()));
        Ok(value)
    }
}

fn missing(path: &str) -> Error {
    Error::runtime(format!("{path} : introuvable"))
}

fn option_table(lua: &Lua, manifest: &Manifest, values: &OptionValues) -> Result<Table> {
    let table = lua.create_table()?;
    for (name, value) in values {
        let is_key = manifest.options.get(name).is_some_and(|option| option.kind == Kind::Key);
        match value {
            OptionValue::Bool(value) => table.set(name.as_str(), *value)?,
            OptionValue::Int(value) => table.set(name.as_str(), *value)?,
            OptionValue::Real(value) => table.set(name.as_str(), *value)?,
            OptionValue::Text(key) if is_key => table.set(name.as_str(), key_code(key))?,
            OptionValue::Text(value) => table.set(name.as_str(), value.as_str())?,
        }
    }
    Ok(table)
}

fn append(mut script: Vec<u8>, code: &[u8]) -> Vec<u8> {
    if !script.ends_with(b"\n") {
        script.extend(b"\r\n");
    }
    script.extend(code);
    script.extend(b"\r\n");
    script
}

/// Le même calcul chiffre et déchiffre.
pub fn crypt(mut bytes: Vec<u8>) -> Vec<u8> {
    for (byte, key) in bytes.iter_mut().zip(SETTINGS_KEY.iter().cycle()) {
        *byte ^= key;
    }
    bytes
}
