//! Yaklaşık maliyet: metraj × kullanıcı tanımlı birim fiyat + fire + KDV.

use crate::materials::Takeoff;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const PRICE_NOTE: &str = "Birim fiyatlar yalnızca örnek başlangıç değerleridir; güncel piyasa fiyatı değildir. Kendi tekliflerinizle değiştirin.";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExtraItem {
    pub name: String,
    pub unit: String,
    pub qty: f64,
    pub price: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct CostSettings {
    /// Kullanıcının değiştirdiği birim fiyatlar (kalem anahtarı → TL).
    pub prices: BTreeMap<String, f64>,
    pub waste_pct: f64,
    pub vat_pct: f64,
    pub contingency_pct: f64,
    /// Kat döşemesi betonu kalınlığı (mm).
    pub slab_thickness: f64,
    /// Radye temel kalınlığı (mm).
    pub foundation_thickness: f64,
    /// Donatı oranı (kg/m³ beton).
    pub rebar_kg_m3: f64,
    pub extras: Vec<ExtraItem>,
}

impl Default for CostSettings {
    fn default() -> Self {
        Self {
            prices: BTreeMap::new(),
            waste_pct: 7.0,
            vat_pct: 20.0,
            contingency_pct: 5.0,
            slab_thickness: 150.0,
            foundation_thickness: 400.0,
            rebar_kg_m3: 100.0,
            extras: Vec::new(),
        }
    }
}

/// Örnek (yer tutucu) varsayılan birim fiyatlar, TL.
pub fn default_price(key: &str) -> f64 {
    match key {
        "beton" => 3500.0,
        "demir" => 35.0,
        "blok_dis" => 110.0,
        "blok_ic" => 60.0,
        "siva" => 220.0,
        "dis_cephe" => 900.0,
        "boya" => 160.0,
        "duvar_seramik" => 800.0,
        "duvar_kagidi" => 350.0,
        "ahsap_kaplama" => 1400.0,
        "sap" => 250.0,
        "parke" => 750.0,
        "seramik" => 800.0,
        "mermer" => 2500.0,
        "hali" => 500.0,
        "beton_zemin" => 250.0,
        "deck" => 1800.0,
        "cati" => 1600.0,
        "cati_yalitim" => 350.0,
        "korkuluk" => 2500.0,
        "site_duvari" => 7500.0,
        "parke_tasi" => 900.0,
        "cim" => 150.0,
        "havuz" => 22000.0,
        "kamelya" => 85000.0,
        "agac" => 4500.0,
        "kapi_dis" => 25000.0,
        "kapi_ic" => 7500.0,
        "kapi_cift" => 14000.0,
        "kapi_surgulu" => 16000.0,
        "kapi_balkon" => 12000.0,
        "pencere" => 6500.0,
        "iscilik_kaba" => 4500.0,
        "iscilik_ince" => 3500.0,
        "tesisat" => 2800.0,
        _ => 0.0,
    }
}

impl CostSettings {
    pub fn price(&self, key: &str) -> f64 {
        self.prices.get(key).copied().unwrap_or_else(|| default_price(key))
    }
}

#[derive(Clone, Debug)]
pub struct CostLine {
    pub key: String,
    pub category: &'static str,
    pub name: String,
    pub unit: String,
    pub net_qty: f64,
    /// Fire dahil miktar.
    pub qty: f64,
    pub price: f64,
    pub total: f64,
}

#[derive(Clone, Debug, Default)]
pub struct CostReport {
    pub lines: Vec<CostLine>,
    pub subtotal: f64,
    pub contingency: f64,
    pub vat: f64,
    pub total: f64,
}

pub fn compute(t: &Takeoff, s: &CostSettings) -> CostReport {
    let mut lines: Vec<CostLine> = t
        .items
        .iter()
        .map(|q| {
            let qty = if q.wasteable { q.qty * (1.0 + s.waste_pct.max(0.0) / 100.0) } else { q.qty };
            // Adetli malzeme (blok vb.) tam sayıya yuvarlanır.
            let qty = if q.unit == "adet" { (qty - 1e-9).ceil() } else { qty };
            let price = s.price(q.key);
            CostLine { key: q.key.into(), category: q.category, name: q.name.into(), unit: q.unit.into(), net_qty: q.qty, qty, price, total: qty * price }
        })
        .collect();
    lines.extend(s.extras.iter().map(|e| CostLine {
        key: String::new(),
        category: "Ek kalemler",
        name: e.name.clone(),
        unit: e.unit.clone(),
        net_qty: e.qty,
        qty: e.qty,
        price: e.price,
        total: e.qty * e.price,
    }));
    let subtotal: f64 = lines.iter().map(|l| l.total).sum();
    let contingency = subtotal * s.contingency_pct.max(0.0) / 100.0;
    let vat = (subtotal + contingency) * s.vat_pct.max(0.0) / 100.0;
    CostReport { lines, subtotal, contingency, vat, total: subtotal + contingency + vat }
}

/// 1234567.8 → "1.234.568"
pub fn money(v: f64) -> String {
    let n = v.round() as i64;
    let digits = n.unsigned_abs().to_string();
    let mut s = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            s.push('.');
        }
        s.push(c);
    }
    if n < 0 {
        format!("-{s}")
    } else {
        s
    }
}
