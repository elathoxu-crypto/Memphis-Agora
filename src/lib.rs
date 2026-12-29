//! First private commerce-domain slice for Memphis Agora. Synthetic data only.
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::{fmt, path::Path};

#[derive(Debug)]
pub enum Error {
    Sql(rusqlite::Error),
    Invalid(&'static str),
    Missing(&'static str),
    Conflict(&'static str),
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Sql(e)
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sql(e) => write!(f, "database error: {e}"),
            Self::Invalid(s) => write!(f, "invalid: {s}"),
            Self::Missing(s) => write!(f, "not found: {s}"),
            Self::Conflict(s) => write!(f, "conflict: {s}"),
        }
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;
fn id(v: &str) -> Result<()> {
    if !v.is_empty()
        && v.len() <= 64
        && v.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
    {
        Ok(())
    } else {
        Err(Error::Invalid("identifier"))
    }
}
fn currency(v: &str) -> Result<()> {
    if matches!(v, "PLN" | "EUR" | "USD") {
        Ok(())
    } else {
        Err(Error::Invalid("currency"))
    }
}
fn ids(values: &[&str]) -> Result<()> {
    for v in values {
        id(v)?;
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogueItem {
    pub sku: String,
    pub unit_minor: i64,
    pub currency: String,
    pub revision: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quote {
    pub tenant: String,
    pub buyer_did: String,
    pub id: String,
    pub sku: String,
    pub quantity: u32,
    pub unit_minor: i64,
    pub total_minor: i64,
    pub currency: String,
    pub catalog_revision: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub tenant: String,
    pub buyer_did: String,
    pub id: String,
    pub quote_id: String,
    pub total_minor: i64,
    pub currency: String,
    pub state: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    PrepareProduction,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub version: u32,
    pub tenant: String,
    pub job_id: String,
    pub order_id: String,
    pub kind: JobKind,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Prepared,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub version: u32,
    pub tenant: String,
    pub job_id: String,
    pub order_id: String,
    pub kind: JobKind,
    pub outcome: Outcome,
}
/// Private projection for Memphis Collective review. It is not approval, payment or execution authority.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CollectiveReview {
    pub version: u32,
    pub application: &'static str,
    pub tenant: String,
    pub subject_id: String,
    pub kind: &'static str,
    pub evidence_state: String,
    pub requires_operator_review: bool,
}

/// Only synthetic identities for the local fixture. No key generation, DID
/// verification or authentication is implemented here. A real adapter must
/// provide the verified Memphis principal through the existing contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DemoActor {
    Alice,
    Bob,
}
impl DemoActor {
    pub fn did_ref(self) -> &'static str {
        match self {
            Self::Alice => "did:memphis:z6MktwupdmLXVVqTzCw4i46r4uGyosGXRnR3XjN4Zq7oMMsw",
            Self::Bob => "did:memphis:z6MkiaMbhXHNA4eJVCCj8dbzKzTgYDKf6crKgHVHid1F1WCT",
        }
    }
}

const APP_ID: i64 = 0x4d41474f;
const SCHEMA_VERSION: i64 = 5;
pub struct Store {
    conn: Connection,
    hold_clock: Box<dyn Fn() -> std::time::SystemTime + Send>,
}
impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }
    pub fn in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }
    fn init(mut conn: Connection) -> Result<Self> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch("PRAGMA foreign_keys=ON;")?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let app_id: i64 = tx.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let objects: i64 = tx.query_row(
            "SELECT count(*) FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'",
            [],
            |r| r.get(0),
        )?;
        if app_id == 0 && version == 0 && objects == 0 {
            tx.pragma_update(None, "application_id", APP_ID)?;
        } else if app_id != APP_ID || !(1..=SCHEMA_VERSION).contains(&version) {
            // Avoid touching an existing Memphis/shop or other unrelated database.
            return Err(Error::Conflict("not a compatible Agora fixture database"));
        }
        tx.execute_batch("
          CREATE TABLE IF NOT EXISTS catalog (tenant TEXT, sku TEXT, price INTEGER NOT NULL CHECK(price>0), currency TEXT NOT NULL, revision INTEGER NOT NULL CHECK(revision>0), PRIMARY KEY(tenant,sku));
          CREATE TABLE IF NOT EXISTS quote (tenant TEXT, id TEXT, buyer_did TEXT NOT NULL, sku TEXT NOT NULL, quantity INTEGER NOT NULL CHECK(quantity>0), unit INTEGER NOT NULL, total INTEGER NOT NULL, currency TEXT NOT NULL, revision INTEGER NOT NULL, PRIMARY KEY(tenant,id));
          CREATE TABLE IF NOT EXISTS orders (tenant TEXT, id TEXT, buyer_did TEXT NOT NULL, quote_id TEXT NOT NULL, total INTEGER NOT NULL, currency TEXT NOT NULL, state TEXT NOT NULL CHECK(state IN ('quoted','demo_paid','prepared')), PRIMARY KEY(tenant,id), UNIQUE(tenant,quote_id), FOREIGN KEY(tenant,quote_id) REFERENCES quote(tenant,id));
          CREATE TABLE IF NOT EXISTS demo_payment (tenant TEXT, event TEXT, order_id TEXT NOT NULL, amount INTEGER NOT NULL, currency TEXT NOT NULL, PRIMARY KEY(tenant,event), UNIQUE(tenant,order_id), FOREIGN KEY(tenant,order_id) REFERENCES orders(tenant,id));
          CREATE TABLE IF NOT EXISTS job (tenant TEXT, id TEXT, order_id TEXT NOT NULL, prepared INTEGER NOT NULL DEFAULT 0 CHECK(prepared IN(0,1)), PRIMARY KEY(tenant,id), UNIQUE(tenant,order_id), FOREIGN KEY(tenant,order_id) REFERENCES orders(tenant,id));")?;
        // V2 adds immutable neutral offer revisions alongside the legacy demo
        // catalogue. No legacy data is copied, guessed, removed or activated.
        tx.execute_batch("CREATE TABLE IF NOT EXISTS offer_revision (merchant TEXT NOT NULL, offer_id TEXT NOT NULL, variant_id TEXT NOT NULL, revision INTEGER NOT NULL CHECK(revision>0), terms TEXT NOT NULL, PRIMARY KEY(merchant,offer_id,variant_id,revision));")?;
        // V3 only extends the same quote ledger with an immutable neutral
        // offer reference. Legacy rows remain legacy, never inferred/mapped.
        tx.execute_batch("CREATE TABLE IF NOT EXISTS quote_neutral_ref (tenant TEXT NOT NULL, quote_id TEXT NOT NULL, offer_id TEXT NOT NULL, variant_id TEXT NOT NULL, revision INTEGER NOT NULL, PRIMARY KEY(tenant,quote_id), FOREIGN KEY(tenant,quote_id) REFERENCES quote(tenant,id), FOREIGN KEY(tenant,offer_id,variant_id,revision) REFERENCES offer_revision(merchant,offer_id,variant_id,revision));")?;
        // V4 adds dates only for explicit synthetic holds. An earlier draft
        // supplies a quantity but cannot tell us which nights to occupy.
        if version < 4 {
            tx.execute_batch(night_holds::SCHEMA)?;
        } else if !tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='fixture_night_hold')",
            [],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Error::Conflict("missing fixture night holds"));
        }
        if version < 5 {
            tx.execute_batch(night_holds::LIFECYCLE_SCHEMA)?;
        }
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        tx.commit()?;
        Ok(Self {
            conn,
            hold_clock: Box::new(std::time::SystemTime::now),
        })
    }
    /// Adds or updates a SKU explicitly in a synthetic tenant. Each version is monotonic.
    pub fn set_catalog(
        &mut self,
        tenant: &str,
        sku: &str,
        price: i64,
        ccy: &str,
        revision: u32,
    ) -> Result<()> {
        ids(&[tenant, sku])?;
        currency(ccy)?;
        if price <= 0 || revision == 0 {
            return Err(Error::Invalid("catalog price/revision"));
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let prior: Option<(i64, String, u32)> = tx
            .query_row(
                "SELECT price,currency,revision FROM catalog WHERE tenant=?1 AND sku=?2",
                params![tenant, sku],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        if let Some((p, c, r)) = prior {
            if r == revision && p == price && c == ccy {
                tx.commit()?;
                return Ok(());
            }
            if revision <= r {
                return Err(Error::Conflict("catalog revision"));
            }
        }
        tx.execute("INSERT INTO catalog VALUES (?1,?2,?3,?4,?5) ON CONFLICT(tenant,sku) DO UPDATE SET price=excluded.price,currency=excluded.currency,revision=excluded.revision",params![tenant,sku,price,ccy,revision])?;
        tx.commit()?;
        Ok(())
    }
    /// Read-only, deterministic tenant-local projection for the fixture application.
    pub fn catalogue(&self, tenant: &str) -> Result<Vec<CatalogueItem>> {
        id(tenant)?;
        let mut stmt = self.conn.prepare("SELECT sku,price,currency,revision FROM catalog WHERE tenant=?1 ORDER BY sku LIMIT 101")?;
        let rows = stmt
            .query_map([tenant], |r| {
                Ok(CatalogueItem {
                    sku: r.get(0)?,
                    unit_minor: r.get(1)?,
                    currency: r.get(2)?,
                    revision: r.get(3)?,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if rows.len() > 100 {
            return Err(Error::Conflict("fixture catalogue limit"));
        }
        Ok(rows)
    }
    fn get_quote_at(conn: &Connection, tenant: &str, q: &str) -> Result<Option<Quote>> {
        if crate::neutral_orders::is_neutral_quote(conn, tenant, q)? {
            return Err(Error::Conflict(
                "neutral quote requires neutral fixture API",
            ));
        }
        Ok(conn.query_row("SELECT sku,quantity,unit,total,currency,revision,buyer_did FROM quote WHERE tenant=?1 AND id=?2",params![tenant,q],|r|Ok(Quote{tenant:tenant.to_owned(),id:q.to_owned(),sku:r.get(0)?,quantity:r.get(1)?,unit_minor:r.get(2)?,total_minor:r.get(3)?,currency:r.get(4)?,catalog_revision:r.get(5)?,buyer_did:r.get(6)?})).optional()?)
    }
    pub fn quote(
        &mut self,
        tenant: &str,
        actor: DemoActor,
        q: &str,
        sku: &str,
        quantity: u32,
    ) -> Result<Quote> {
        let buyer_did = actor.did_ref();
        ids(&[tenant, q, sku])?;
        if !(1..=1000).contains(&quantity) {
            return Err(Error::Invalid("quantity"));
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if let Some(old) = Self::get_quote_at(&tx, tenant, q)? {
            if old.sku != sku || old.quantity != quantity || old.buyer_did != buyer_did {
                return Err(Error::Conflict("quote id reused"));
            }
            tx.commit()?;
            return Ok(old);
        }
        let (unit, ccy, rev): (i64, String, u32) = tx
            .query_row(
                "SELECT price,currency,revision FROM catalog WHERE tenant=?1 AND sku=?2",
                params![tenant, sku],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?
            .ok_or(Error::Missing("catalog SKU"))?;
        let total = unit
            .checked_mul(quantity.into())
            .ok_or(Error::Invalid("total overflow"))?;
        tx.execute(
            "INSERT INTO quote VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![tenant, q, buyer_did, sku, quantity, unit, total, ccy, rev],
        )?;
        tx.commit()?;
        Ok(Quote {
            tenant: tenant.into(),
            buyer_did: buyer_did.into(),
            id: q.into(),
            sku: sku.into(),
            quantity,
            unit_minor: unit,
            total_minor: total,
            currency: ccy,
            catalog_revision: rev,
        })
    }
    fn order_at(conn: &Connection, tenant: &str, o: &str) -> Result<Option<Order>> {
        Ok(conn
            .query_row(
                "SELECT quote_id,total,currency,state,buyer_did FROM orders WHERE tenant=?1 AND id=?2",
                params![tenant, o],
                |r| {
                    Ok(Order {
                        tenant: tenant.into(),
                        id: o.into(),
                        quote_id: r.get(0)?,
                        total_minor: r.get(1)?,
                        currency: r.get(2)?,
                        state: r.get(3)?,
                        buyer_did: r.get(4)?,
                    })
                },
            )
            .optional()?)
    }
    pub fn order(&self, tenant: &str, o: &str) -> Result<Order> {
        ids(&[tenant, o])?;
        Self::order_at(&self.conn, tenant, o)?.ok_or(Error::Missing("order"))
    }
    /// Fixture-only actor-scoped view; not a production authentication check.
    pub fn order_for_demo_actor(&self, tenant: &str, actor: DemoActor, o: &str) -> Result<Order> {
        let order = self.order(tenant, o)?;
        if order.buyer_did != actor.did_ref() {
            return Err(Error::Missing("order"));
        }
        Ok(order)
    }
    pub fn create_order(
        &mut self,
        tenant: &str,
        actor: DemoActor,
        o: &str,
        q: &str,
    ) -> Result<Order> {
        ids(&[tenant, o, q])?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if crate::neutral_orders::is_neutral_quote(&tx, tenant, q)? {
            return Err(Error::Conflict(
                "neutral quote requires neutral fixture API",
            ));
        }
        if let Some(old) = Self::order_at(&tx, tenant, o)? {
            if old.quote_id != q || old.buyer_did != actor.did_ref() {
                return Err(Error::Conflict("order id reused"));
            }
            tx.commit()?;
            return Ok(old);
        }
        let quote = Self::get_quote_at(&tx, tenant, q)?.ok_or(Error::Missing("quote"))?;
        if quote.buyer_did != actor.did_ref() {
            return Err(Error::Missing("quote"));
        }
        let used: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM orders WHERE tenant=?1 AND quote_id=?2)",
            params![tenant, q],
            |r| r.get(0),
        )?;
        if used {
            return Err(Error::Conflict("quote already used"));
        }
        tx.execute(
            "INSERT INTO orders VALUES (?1,?2,?3,?4,?5,?6,'quoted')",
            params![
                tenant,
                o,
                quote.buyer_did,
                q,
                quote.total_minor,
                quote.currency
            ],
        )?;
        tx.commit()?;
        self.order(tenant, o)
    }
    fn job_for_order(conn: &Connection, tenant: &str, o: &str) -> Result<Job> {
        let j: String = conn
            .query_row(
                "SELECT id FROM job WHERE tenant=?1 AND order_id=?2",
                params![tenant, o],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Missing("job"))?;
        Ok(Job {
            version: 1,
            tenant: tenant.into(),
            job_id: j,
            order_id: o.into(),
            kind: JobKind::PrepareProduction,
        })
    }
    /// Test-only fake payment, never talks to a payment provider. Record plus job are one transaction.
    pub fn simulate_payment(
        &mut self,
        tenant: &str,
        o: &str,
        event: &str,
        amount: i64,
        ccy: &str,
    ) -> Result<Job> {
        ids(&[tenant, o, event])?;
        currency(ccy)?;
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let order = Self::order_at(&tx, tenant, o)?.ok_or(Error::Missing("order"))?;
        if crate::neutral_orders::is_neutral_quote(&tx, tenant, &order.quote_id)? {
            return Err(Error::Conflict("neutral fixture has no settlement path"));
        }
        let old: Option<(String, i64, String)> = tx
            .query_row(
                "SELECT order_id,amount,currency FROM demo_payment WHERE tenant=?1 AND event=?2",
                params![tenant, event],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        if let Some((prior, prior_amount, prior_ccy)) = old {
            if prior != o || prior_amount != amount || prior_ccy != ccy {
                return Err(Error::Conflict("event id reused"));
            }
            let job = Self::job_for_order(&tx, tenant, o)?;
            tx.commit()?;
            return Ok(job);
        }
        if order.total_minor != amount || order.currency != ccy {
            return Err(Error::Conflict("payment amount or currency"));
        }
        if order.state != "quoted" {
            return Err(Error::Conflict("order not payable"));
        }
        tx.execute(
            "INSERT INTO demo_payment VALUES (?1,?2,?3,?4,?5)",
            params![tenant, event, o, amount, ccy],
        )?;
        tx.execute(
            "INSERT INTO job(tenant,id,order_id) VALUES (?1,?2,?2)",
            params![tenant, o],
        )?;
        tx.execute(
            "UPDATE orders SET state='demo_paid' WHERE tenant=?1 AND id=?2",
            params![tenant, o],
        )?;
        let job = Self::job_for_order(&tx, tenant, o)?;
        tx.commit()?;
        Ok(job)
    }
    pub fn pending(&self, tenant: &str) -> Result<Vec<Job>> {
        id(tenant)?;
        let mut s = self
            .conn
            .prepare("SELECT id,order_id FROM job WHERE tenant=?1 AND prepared=0 ORDER BY id")?;
        let items = s
            .query_map([tenant], |r| {
                Ok(Job {
                    version: 1,
                    tenant: tenant.into(),
                    job_id: r.get(0)?,
                    order_id: r.get(1)?,
                    kind: JobKind::PrepareProduction,
                })
            })?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        Ok(items)
    }
    /// Synthetic receipt application; local fixture only. A receipt does not authorize shop changes.
    pub fn accept_receipt(&mut self, r: &Receipt) -> Result<Order> {
        ids(&[&r.tenant, &r.job_id, &r.order_id])?;
        if r.version != 1 {
            return Err(Error::Invalid("receipt version"));
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (o, prepared): (String, bool) = tx
            .query_row(
                "SELECT order_id,prepared FROM job WHERE tenant=?1 AND id=?2",
                params![r.tenant, r.job_id],
                |x| Ok((x.get(0)?, x.get(1)?)),
            )
            .optional()?
            .ok_or(Error::Missing("job"))?;
        if o != r.order_id {
            return Err(Error::Conflict("receipt order mismatch"));
        }
        if !prepared {
            let order = Self::order_at(&tx, &r.tenant, &o)?.ok_or(Error::Missing("order"))?;
            if order.state != "demo_paid" {
                return Err(Error::Conflict("order state"));
            }
            tx.execute(
                "UPDATE job SET prepared=1 WHERE tenant=?1 AND id=?2",
                params![r.tenant, r.job_id],
            )?;
            tx.execute(
                "UPDATE orders SET state='prepared' WHERE tenant=?1 AND id=?2",
                params![r.tenant, o],
            )?;
        }
        tx.commit()?;
        self.order(&r.tenant, &r.order_id)
    }
    pub fn collective_review(&self, tenant: &str, o: &str) -> Result<CollectiveReview> {
        let x = self.order(tenant, o)?;
        Ok(CollectiveReview {
            version: 1,
            application: "memphis-agora",
            tenant: x.tenant,
            subject_id: x.id,
            kind: "commerce_status_review",
            evidence_state: x.state,
            requires_operator_review: true,
        })
    }
}

pub mod availability;
pub mod extensions;
pub mod night_holds;
pub mod starter;

pub mod offers;

pub mod fulfillment_v2;

pub mod neutral_orders;
