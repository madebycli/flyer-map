//! The storage of an Aktion in its Durable Object: one table of named blocks in the object's SQLite (`ctx.storage.sql`). A write of several
//! blocks is one `ctx.storage.transactionSync`, which undoes everything when its callback throws. The free plan counts every row written,
//! and each block is one row: a beat is one row, or a handful when the state is saved with it (Plan 062 §5a).
use fm_aktion::{Fault, Journal};
use js_sys::{Array, Function, Reflect, Uint8Array};
use wasm_bindgen::{closure::ScopedClosure, JsCast, JsValue};
use worker::State;

pub struct DoJournal {
    sql: JsValue,
    exec: Function,
    storage: JsValue,
    transaction_sync: Function,
}

fn describe(e: &JsValue) -> String {
    e.as_string().or_else(|| Reflect::get(e, &JsValue::from_str("message")).ok().and_then(|m| m.as_string())).unwrap_or_else(|| "a JavaScript error".into())
}

/// A failure of the host. The one that says the day's allowance is used up is told apart: the devices then keep their edits and wait.
fn fault(e: &JsValue) -> Fault {
    let text = describe(e);
    if text.to_ascii_lowercase().contains("exceeded") || text.to_ascii_lowercase().contains("quota") {
        Fault::Quota
    } else {
        Fault::Failed(text)
    }
}

fn get(of: &JsValue, name: &str) -> Result<JsValue, Fault> {
    Reflect::get(of, &JsValue::from_str(name)).map_err(|e| fault(&e))
}

fn function(of: &JsValue, name: &str) -> Result<Function, Fault> {
    get(of, name)?.dyn_into::<Function>().map_err(|_| Fault::Failed(format!("{name} is not a function")))
}

impl DoJournal {
    pub fn new(state: &State) -> Result<DoJournal, Fault> {
        let raw: &JsValue = state.as_raw().as_ref();
        let storage = get(raw, "storage")?;
        let sql = get(&storage, "sql")?;
        let journal = DoJournal { exec: function(&sql, "exec")?, sql, transaction_sync: function(&storage, "transactionSync")?, storage };
        journal.run("CREATE TABLE IF NOT EXISTS blocks (k TEXT PRIMARY KEY, v BLOB NOT NULL)", &[])?;
        Ok(journal)
    }

    fn run(&self, query: &str, params: &[JsValue]) -> Result<Array, Fault> {
        let args = Array::new();
        args.push(&JsValue::from_str(query));
        for p in params {
            args.push(p);
        }
        let cursor = self.exec.apply(&self.sql, &args).map_err(|e| fault(&e))?;
        let rows = function(&cursor, "raw")?.call0(&cursor).map_err(|e| fault(&e))?;
        Ok(Array::from(&rows))
    }
}

impl Journal for DoJournal {
    fn get(&mut self, key: &str) -> Result<Option<Vec<u8>>, Fault> {
        let rows = self.run("SELECT v FROM blocks WHERE k = ?", &[JsValue::from_str(key)])?;
        let Some(row) = rows.iter().next() else { return Ok(None) };
        let cell = Array::from(&row).get(0);
        // a blob comes back as an ArrayBuffer
        Ok(Some(Uint8Array::new(&cell).to_vec()))
    }

    fn write(&mut self, puts: Vec<(String, Vec<u8>)>) -> Result<(), Fault> {
        if puts.is_empty() {
            return Ok(());
        }
        let mut failed: Option<Fault> = None;
        let called = {
            let (this, slot) = (&*self, &mut failed);
            let mut body = || -> Result<JsValue, JsValue> {
                for (key, value) in &puts {
                    let bytes = Uint8Array::from(value.as_slice());
                    if let Err(f) = this.run("INSERT OR REPLACE INTO blocks (k, v) VALUES (?, ?)", &[JsValue::from_str(key), bytes.buffer().into()]) {
                        *slot = Some(f);
                        // throwing is how the object is told to undo what was written
                        return Err(JsValue::from_str("rolled back"));
                    }
                }
                Ok(JsValue::UNDEFINED)
            };
            let callback = ScopedClosure::borrow_mut(&mut body);
            self.transaction_sync.call1(&self.storage, callback.as_ref())
        };
        match (failed, called) {
            (Some(f), _) => Err(f),
            (None, Err(e)) => Err(fault(&e)),
            (None, Ok(_)) => Ok(()),
        }
    }
}
