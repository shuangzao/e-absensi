//! Query builder terparameterisasi untuk repository.
//! Handler/service tidak menulis SQL; repository menyusun query lewat builder ini.
//! SQL mentah hanya boleh di repository untuk query kompleks (agregat/CTE/join majemuk)
//! dan wajib diberi komentar alasan.

use rusqlite::{Connection, Row, ToSql, params_from_iter, types::Value as SqlValue};

#[derive(Clone)]
pub enum Expr {
    Column(&'static str),
    Raw(&'static str),
    Param(SqlValue),
}
impl From<i64> for Expr { fn from(v:i64)->Self{Self::Param(v.into())} }
impl From<i32> for Expr { fn from(v:i32)->Self{Self::Param((v as i64).into())} }
impl From<f64> for Expr { fn from(v:f64)->Self{Self::Param(v.into())} }
impl From<bool> for Expr { fn from(v:bool)->Self{Self::Param((v as i64).into())} }
impl From<&str> for Expr { fn from(v:&str)->Self{Self::Param(v.to_string().into())} }
impl From<String> for Expr { fn from(v:String)->Self{Self::Param(v.into())} }
impl From<Option<String>> for Expr { fn from(v:Option<String>)->Self{Self::Param(v.into())} }
impl From<Option<i64>> for Expr { fn from(v:Option<i64>)->Self{Self::Param(v.into())} }
impl From<Option<f64>> for Expr { fn from(v:Option<f64>)->Self{Self::Param(v.into())} }
impl From<Option<&str>> for Expr { fn from(v:Option<&str>)->Self{Self::Param(v.map(str::to_string).into())} }
pub fn col(name:&'static str)->Expr{Expr::Column(name)}
pub fn raw(sql:&'static str)->Expr{Expr::Raw(sql)}
pub fn now()->Expr{Expr::Raw("datetime('now')")}

fn render(expr:&Expr, params:&mut Vec<SqlValue>)->String{
    match expr {
        Expr::Column(c)|Expr::Raw(c)=>(*c).to_string(),
        Expr::Param(v)=>{params.push(v.clone());format!("?{}",params.len())}
    }
}

pub struct Select {
    columns: Vec<Expr>, table: &'static str, joins: Vec<String>,
    wheres: Vec<String>, params: Vec<SqlValue>, group_by: Option<&'static str>,
    order_by: Option<String>, limit: Option<i64>,
}
impl Select {
    pub fn table(table:&'static str)->Self{Self{columns:vec![col("*")],table,joins:vec![],wheres:vec![],params:vec![],group_by:None,order_by:None,limit:None}}
    pub fn columns(mut self, columns:Vec<Expr>)->Self{self.columns=columns;self}
    pub fn join(mut self, join:&'static str)->Self{self.joins.push(join.to_string());self}
    pub fn where_expr(mut self, sql:&'static str)->Self{self.wheres.push(sql.to_string());self}
    pub fn where_eq(mut self, column:&'static str, value:impl Into<Expr>)->Self{
        let mut p=std::mem::take(&mut self.params);
        let rendered=render(&value.into(),&mut p);self.params=p;
        self.wheres.push(format!("{column}={rendered}"));self
    }
    pub fn where_op(mut self, column:&'static str, op:&'static str, value:impl Into<Expr>)->Self{
        let mut p=std::mem::take(&mut self.params);
        let rendered=render(&value.into(),&mut p);self.params=p;
        self.wheres.push(format!("{column}{op}{rendered}"));self
    }
    pub fn where_in(mut self, column:&'static str, values:&[i64])->Self{
        let marks:Vec<String>=values.iter().map(|v|{self.params.push((*v).into());format!("?{}",self.params.len())}).collect();
        self.wheres.push(format!("{column} IN ({})",marks.join(",")));self
    }
    pub fn group_by(mut self, v:&'static str)->Self{self.group_by=Some(v);self}
    pub fn order_by(mut self, v:&'static str)->Self{self.order_by=Some(v.to_string());self}
    pub fn limit(mut self, v:i64)->Self{self.limit=Some(v);self}
    fn build(mut self)->(String,Vec<SqlValue>){
        let mut params=std::mem::take(&mut self.params);
        // Parameter WHERE sudah dinomori lebih dulu; kolom ekspresi kompleks
        // yang mengandung parameter tidak dipakai lewat builder ini.
        let cols:Vec<String>=self.columns.iter().map(|c|render(c,&mut params)).collect();
        let mut sql=format!("SELECT {} FROM {}",cols.join(","),self.table);
        for j in &self.joins{sql.push(' ');sql.push_str(j);}
        if !self.wheres.is_empty(){sql.push_str(" WHERE ");sql.push_str(&self.wheres.join(" AND "));}
        if let Some(g)=self.group_by{sql.push_str(" GROUP BY ");sql.push_str(g);}
        if let Some(o)=self.order_by{sql.push_str(" ORDER BY ");sql.push_str(&o);}
        if let Some(l)=self.limit{sql.push_str(&format!(" LIMIT {l}"));}
        (sql,params)
    }
    pub fn first<T,F>(self,c:&Connection,map:F)->rusqlite::Result<T>
    where F:FnMut(&Row<'_>)->rusqlite::Result<T>{
        let (sql,params)=self.limit(1).build();
        c.query_row(&sql,params_from_iter(params.iter()),map)
    }
    pub fn get<T,F>(self,c:&Connection,mut map:F)->Vec<T>
    where F:FnMut(&Row<'_>)->rusqlite::Result<T>{
        let (sql,params)=self.build();
        let Ok(mut stmt)=c.prepare_cached(&sql) else{return vec![]};
        let Ok(rows)=stmt.query_map(params_from_iter(params.iter()),|r|map(r)) else{return vec![]};
        rows.filter_map(Result::ok).collect()
    }
    pub fn count(self,c:&Connection)->i64{
        self.columns(vec![raw("COUNT(*)")]).first(c,|r|r.get(0)).unwrap_or(0)
    }
    pub fn exists(self,c:&Connection)->bool{self.count(c)>0}
}

pub struct Insert { table:&'static str, values:Vec<(&'static str,Expr)>, conflict:Option<&'static str>, ignore:bool }
impl Insert {
    pub fn into(table:&'static str)->Self{Self{table,values:vec![],conflict:None,ignore:false}}
    pub fn value(mut self,column:&'static str,value:impl Into<Expr>)->Self{self.values.push((column,value.into()));self}
    pub fn expr(mut self,column:&'static str,value:Expr)->Self{self.values.push((column,value));self}
    pub fn or_ignore(mut self)->Self{self.ignore=true;self}
    pub fn on_conflict(mut self,sql:&'static str)->Self{self.conflict=Some(sql);self}
    pub fn execute(self,c:&Connection)->rusqlite::Result<usize>{
        let mut params=vec![];
        let cols:Vec<&str>=self.values.iter().map(|(c,_)|*c).collect();
        let vals:Vec<String>=self.values.iter().map(|(_,v)|render(v,&mut params)).collect();
        let verb=if self.ignore{"INSERT OR IGNORE"}else{"INSERT"};
        let mut sql=format!("{verb} INTO {}({}) VALUES({})",self.table,cols.join(","),vals.join(","));
        if let Some(conflict)=self.conflict{sql.push(' ');sql.push_str(conflict);}
        c.execute(&sql,params_from_iter(params.iter()))
    }
}

pub struct Update { table:&'static str, values:Vec<(&'static str,Expr)>, wheres:Vec<String>, params:Vec<SqlValue> }
impl Update {
    pub fn table(table:&'static str)->Self{Self{table,values:vec![],wheres:vec![],params:vec![]}}
    pub fn set(mut self,column:&'static str,value:impl Into<Expr>)->Self{self.values.push((column,value.into()));self}
    pub fn set_expr(mut self,column:&'static str,value:Expr)->Self{self.values.push((column,value));self}
    pub fn where_eq(mut self,column:&'static str,value:impl Into<Expr>)->Self{
        // Nomor parameter WHERE dihitung setelah SET saat build; simpan placeholder unik.
        let idx=self.params.len();self.params.push(match value.into(){Expr::Param(v)=>v,_=>SqlValue::Null});
        self.wheres.push(format!("{column}=@@{idx}@@"));self
    }
    pub fn where_expr(mut self,sql:&'static str)->Self{self.wheres.push(sql.to_string());self}
    pub fn where_in(mut self,column:&'static str,values:&[i64])->Self{
        let marks:Vec<String>=values.iter().map(|v|{let idx=self.params.len();self.params.push((*v).into());format!("@@{idx}@@")}).collect();
        self.wheres.push(format!("{column} IN ({})",marks.join(",")));self
    }
    pub fn execute(self,c:&Connection)->rusqlite::Result<usize>{
        let mut params=vec![];
        let sets:Vec<String>=self.values.iter().map(|(col,v)|format!("{col}={}",render(v,&mut params))).collect();
        let offset=params.len();
        let mut wheres=self.wheres.join(" AND ");
        for i in (0..self.params.len()).rev(){wheres=wheres.replace(&format!("@@{i}@@"),&format!("?{}",offset+i+1));}
        params.extend(self.params);
        let mut sql=format!("UPDATE {} SET {}",self.table,sets.join(","));
        if !wheres.is_empty(){sql.push_str(" WHERE ");sql.push_str(&wheres);}
        c.execute(&sql,params_from_iter(params.iter()))
    }
}

pub struct Delete { table:&'static str, wheres:Vec<String>, params:Vec<SqlValue> }
impl Delete {
    pub fn from(table:&'static str)->Self{Self{table,wheres:vec![],params:vec![]}}
    pub fn where_eq(mut self,column:&'static str,value:impl Into<Expr>)->Self{
        let mut p=std::mem::take(&mut self.params);let rendered=render(&value.into(),&mut p);self.params=p;
        self.wheres.push(format!("{column}={rendered}"));self
    }
    pub fn where_expr(mut self,sql:&'static str)->Self{self.wheres.push(sql.to_string());self}
    pub fn execute(self,c:&Connection)->rusqlite::Result<usize>{
        let mut sql=format!("DELETE FROM {}",self.table);
        if !self.wheres.is_empty(){sql.push_str(" WHERE ");sql.push_str(&self.wheres.join(" AND "));}
        c.execute(&sql,params_from_iter(self.params.iter()))
    }
}

/// Escape hatch repository untuk query kompleks saja (agregat majemuk/CTE).
/// Pemanggil wajib menulis komentar alasan kompleks di atas pemakaian.
pub fn complex_first<T,F>(c:&Connection,sql:&str,params:&[&dyn ToSql],map:F)->rusqlite::Result<T>
where F:FnMut(&Row<'_>)->rusqlite::Result<T>{c.query_row(sql,params,map)}
pub fn complex_get<T,F>(c:&Connection,sql:&str,params:&[&dyn ToSql],mut map:F)->Vec<T>
where F:FnMut(&Row<'_>)->rusqlite::Result<T>{
    let Ok(mut stmt)=c.prepare_cached(sql) else{return vec![]};
    let Ok(rows)=stmt.query_map(params,|r|map(r)) else{return vec![]};
    rows.filter_map(Result::ok).collect()
}
pub fn complex_execute(c:&Connection,sql:&str,params:&[&dyn ToSql])->rusqlite::Result<usize>{c.execute(sql,params)}
