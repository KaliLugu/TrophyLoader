//! Runtime Lua des scripts de mods (voir `setup.rs`).
//!
//! Un script vient d'un inconnu : il n'a accès ni aux fichiers, ni au système,
//! ni au réseau, et sa mémoire et son temps sont limités. Tout ce qu'il peut
//! faire est exposé explicitement, fonction par fonction.
//!
//! Limite connue : le temps n'est contrôlé qu'entre deux instructions Lua. Un
//! motif très coûteux dans `string.find` peut donc bloquer : ne pas lancer de
//! script sur le thread de l'interface.

use std::time::{Duration, Instant};

use mlua::{
    chunk::ChunkMode, Error, HookTriggers, Lua, LuaOptions, Result, StdLib, Value, VmState,
};

/// Les scripts modifient des fichiers du jeu entiers, dont certains font 30 Mo.
const MAX_MEMORY: usize = 256 << 20;
const MAX_TIME: Duration = Duration::from_secs(20);

/// Tout ce qui n'est pas dans cette liste est retiré. Absents volontaires :
/// - `os`, `io`, `package`, `require`, `debug`, `dofile`, `loadfile` : accès au système ;
/// - `load` : accepte du bytecode, qui permet de sortir du bac à sable ;
/// - `xpcall` : son gestionnaire d'erreur échappe à la limite de temps ;
/// - `coroutine` : la limite de temps ne suit pas les coroutines ;
/// - `collectgarbage` : peut arrêter le ramasse-miettes.
const ALLOWED: [&str; 23] = [
    "_G",
    "_VERSION",
    "assert",
    "error",
    "getmetatable",
    "ipairs",
    "math",
    "next",
    "pairs",
    "pcall",
    "print",
    "rawequal",
    "rawget",
    "rawlen",
    "rawset",
    "select",
    "setmetatable",
    "string",
    "table",
    "tonumber",
    "tostring",
    "type",
    "utf8",
];

/// Les finaliseurs `__gc` s'exécutent hors de la limite de temps.
const FORBID_GC: &str = r#"
    local setmetatable, rawget, type, error = setmetatable, rawget, type, error
    return function(object, meta)
        if type(meta) == "table" and rawget(meta, "__gc") ~= nil then
            error("__gc is not allowed", 2)
        end
        return setmetatable(object, meta)
    end
"#;

pub struct Runtime {
    lua: Lua,
}

impl Runtime {
    pub fn new() -> Result<Self> {
        let libs = StdLib::MATH | StdLib::STRING | StdLib::TABLE | StdLib::UTF8;
        let lua = Lua::new_with(libs, LuaOptions::default())?;
        lua.set_memory_limit(MAX_MEMORY)?;

        let globals = lua.globals();
        globals.set("setmetatable", lua.load(FORBID_GC).eval::<Value>()?)?;
        let names: Vec<String> =
            globals.pairs::<String, Value>().map(|pair| Ok(pair?.0)).collect::<Result<_>>()?;
        for name in names {
            if !ALLOWED.contains(&name.as_str()) {
                globals.set(name, Value::Nil)?;
            }
        }
        Ok(Self { lua })
    }

    /// Exécute `work` en limitant le temps de tous les scripts qu'il lance.
    pub fn limited<R>(&self, work: impl FnOnce(&Lua) -> Result<R>) -> Result<R> {
        self.limited_to(MAX_TIME, work)
    }

    fn limited_to<R>(&self, time: Duration, work: impl FnOnce(&Lua) -> Result<R>) -> Result<R> {
        let deadline = Instant::now() + time;
        self.lua.set_hook(HookTriggers::new().every_nth_instruction(1000), move |lua, _| {
            if Instant::now() < deadline {
                return Ok(VmState::Continue);
            }
            // Un `pcall` en boucle rattraperait l'erreur : à partir d'ici, chaque
            // instruction échoue, y compris celles de la boucle.
            lua.set_hook(HookTriggers::new().every_nth_instruction(1), |_, _| Err(timeout()))?;
            Err(timeout())
        })?;
        work(&self.lua)
    }
}

/// Exécute un script et renvoie sa valeur. `name` sert dans les messages d'erreur.
pub fn eval(lua: &Lua, name: &str, source: &[u8]) -> Result<Value> {
    // Texte uniquement : le bytecode n'est pas vérifié par Lua.
    lua.load(source).set_name(name).set_mode(ChunkMode::Text).eval()
}

fn timeout() -> Error {
    Error::runtime("script stopped: time limit reached")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_in(runtime: &Runtime, source: &str) -> Result<()> {
        let time = Duration::from_millis(200);
        runtime.limited_to(time, |lua| eval(lua, "test", source.as_bytes()).map(drop))
    }

    fn run(source: &str) -> Result<()> {
        run_in(&Runtime::new()?, source)
    }

    #[test]
    fn runs_ordinary_lua() {
        run(r#"
            local t = setmetatable({}, { __index = function(_, k) return k .. "!" end })
            assert(t.salut == "salut!")
            assert(math.max(1, 3) == 3 and ("a"):rep(3) == "aaa" and #table.pack(1, 2) == 2)
            assert(not pcall(error, "x"))
        "#)
        .unwrap();
    }

    #[test]
    fn only_allowed_globals_exist() {
        let runtime = Runtime::new().unwrap();
        let mut names: Vec<String> =
            runtime.lua.globals().pairs::<String, Value>().map(|p| p.unwrap().0).collect();
        names.sort();
        assert_eq!(names, ALLOWED);
        run("assert(not os and not io and not require and not load and not dofile)").unwrap();
    }

    #[test]
    fn bytecode_is_refused() {
        assert!(run("\x1bLua").is_err());
    }

    #[test]
    fn endless_scripts_are_stopped() {
        for source in [
            "while true do end",
            "while true do pcall(function() while true do end end) end",
            "local function f() pcall(f) while true do end end f()",
        ] {
            let error = run(source).unwrap_err().to_string();
            assert!(error.contains("time limit"), "{source}: {error}");
        }
        assert!(run("setmetatable({}, { __gc = function() while true do end end })").is_err());
    }

    #[test]
    fn a_stopped_runtime_can_run_again() {
        let runtime = Runtime::new().unwrap();
        assert!(run_in(&runtime, "while true do end").is_err());
        run_in(&runtime, "local n = 0 for i = 1, 10000 do n = n + i end").unwrap();
    }

    #[test]
    fn memory_is_limited() {
        assert!(run("local s = ('x'):rep(1 << 30)").is_err());
    }
}
