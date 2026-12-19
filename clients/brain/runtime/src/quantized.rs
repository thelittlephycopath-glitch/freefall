//! Packed signed INT4 row-wise matrix and dependency-free matrix-vector kernel.
#[derive(Debug, Clone, PartialEq)]
pub struct Q4Matrix { rows: usize, cols: usize, packed: Vec<u8>, scales: Vec<f32> }
impl Q4Matrix {
    pub fn from_f32(rows: usize, cols: usize, values: &[f32]) -> Result<Self,String> {
        if rows==0 || cols==0 || values.len()!=rows.saturating_mul(cols) { return Err("invalid matrix dimensions".into()); }
        let mut packed=vec![0u8;(values.len()+1)/2]; let mut scales=Vec::with_capacity(rows);
        for r in 0..rows {
            let row=&values[r*cols..(r+1)*cols];
            let max=row.iter().fold(0.0f32,|m,v|m.max(v.abs()));
            let scale=if max==0.0 {1.0} else {max/7.0}; scales.push(scale);
            for (c,value) in row.iter().enumerate() {
                let q=(value/scale).round().clamp(-8.0,7.0) as i8;
                let nibble=(q as u8)&0x0f; let i=r*cols+c;
                if i%2==0 {packed[i/2]=nibble;} else {packed[i/2]|=nibble<<4;}
            }
        }
        Ok(Self{rows,cols,packed,scales})
    }
    fn value(&self,r:usize,c:usize)->f32 {
        let i=r*self.cols+c; let b=self.packed[i/2];
        let n=if i%2==0 {b&15} else {b>>4};
        let q=if n&8!=0 {(n as i8)-16} else {n as i8};
        q as f32*self.scales[r]
    }
    pub fn matvec(&self,input:&[f32])->Result<Vec<f32>,String>{
        if input.len()!=self.cols{return Err("input width mismatch".into());}
        let mut out=vec![0.0;self.rows];
        for (r,y) in out.iter_mut().enumerate(){for (c,x) in input.iter().enumerate(){*y+=self.value(r,c)*x;}}
        Ok(out)
    }
    pub fn dimensions(&self)->(usize,usize){(self.rows,self.cols)}
    pub fn packed_bytes(&self)->usize{self.packed.len()+self.scales.len()*4}
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn q4_kernel_approximates_f32(){let m=Q4Matrix::from_f32(2,3,&[1.0,-2.0,0.5,0.0,0.0,0.0]).unwrap();let y=m.matvec(&[2.0,1.0,2.0]).unwrap();assert!((y[0]-1.0).abs()<0.5);assert_eq!(y[1],0.0);assert!(m.packed_bytes()<24);}
    #[test] fn rejects_bad_width(){let m=Q4Matrix::from_f32(1,2,&[1.0,2.0]).unwrap();assert!(m.matvec(&[1.0]).is_err());}
}
