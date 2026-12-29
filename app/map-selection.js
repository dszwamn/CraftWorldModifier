// Rectangles remain the simple wire format. A sparse selection uses sorted,
// non-adjacent [row, first column, last column] runs, inclusive at both ends.
window.CTWMapSelection=(()=>{
  'use strict';
  const rect=(p,q)=>({left:Math.min(p.col,q.col),right:Math.max(p.col,q.col),
    top:Math.min(p.row,q.row),bottom:Math.max(p.row,q.row)});
  const box=a=>a&&({left:a.left,top:a.top,right:a.right,bottom:a.bottom});
  const key=a=>a?[a.left,a.top,a.right,a.bottom].join(',')+(a.runs?'/'+JSON.stringify(a.runs):''):'';
  const size=a=>!a?0:a.runs?a.runs.reduce((n,[,l,r])=>n+r-l+1,0):(a.right-a.left+1)*(a.bottom-a.top+1);
  const first=a=>a&&({col:a.runs?.[0][1]??a.left,row:a.top});
  function valid(d,a){
    if(!d||!a||!['left','top','right','bottom'].every(k=>Number.isInteger(a[k]))||
       a.left<0||a.top<0||a.right>=d.width||a.bottom>=d.height||a.left>a.right||a.top>a.bottom)return false;
    if(!Object.hasOwn(a,'runs'))return true;
    if(!Array.isArray(a.runs)||!a.runs.length||a.runs.length>d.width*d.height)return false;
    let row=-1,end=-1,left=Infinity,right=-1;
    for(const v of a.runs){
      if(!Array.isArray(v)||v.length!==3||!v.every(Number.isInteger))return false;
      const [y,l,r]=v;
      if(y<row||y===row&&l<=end+1||l<a.left||r>a.right||l>r)return false;
      left=Math.min(left,l);right=Math.max(right,r);row=y;end=r;
    }
    return a.runs[0][0]===a.top&&row===a.bottom&&left===a.left&&right===a.right&&size(a)<size(box(a));
  }
  function contains(a,p){
    if(!a||!p||!Number.isInteger(p.col)||!Number.isInteger(p.row)||
        p.col<a.left||p.col>a.right||p.row<a.top||p.row>a.bottom)return false;
    if(!a.runs)return true;
    let lo=0,hi=a.runs.length;
    while(lo<hi){
      const i=(lo+hi)>>1,[y,l,r]=a.runs[i];
      if(y<p.row||y===p.row&&r<p.col)lo=i+1;
      else if(y>p.row||l>p.col)hi=i;
      else return true;
    }
    return false;
  }
  function rows(a,visit){
    if(!a)return;
    if(a.runs){for(const [y,l,r] of a.runs)visit(y,l,r);}
    else for(let y=a.top;y<=a.bottom;y++)visit(y,a.left,a.right);
  }
  function each(d,a,visit){
    let i=0;
    rows(a,(y,l,r)=>{for(let x=l;x<=r;x++)visit(y*d.width+x,i++);});
  }
  function combine(a,b,operation){
    if(operation==='new'||!a&&operation==='add')return box(b);
    if(!a)return null;
    const union=operation==='add';
    const runs=[];let left=Infinity,right=-1,count=0;
    function append(y,l,r){
      if(r<l)return;
      const last=runs.at(-1);
      if(last&&last[0]===y&&l<=last[2]+1){
        if(last[2]>=r)return;
        count+=r-last[2];last[2]=r;
      }else{runs.push([y,l,r]);count+=r-l+1;}
      left=Math.min(left,l);right=Math.max(right,r);
    }
    // Recompute against the selection at pointer-down, not the previous
    // pointer-move. Dragging back shrinks the temporary rectangle.
    if(union){
      let row=b.top;
      rows(a,(y,l,r)=>{
        while(row<=b.bottom&&(row<y||row===y&&b.left<=l)){append(row++,b.left,b.right);}
        append(y,l,r);
      });
      while(row<=b.bottom)append(row++,b.left,b.right);
    }else if(operation==='subtract'){
      rows(a,(y,l,r)=>{
        if(y<b.top||y>b.bottom||l>b.right||r<b.left)append(y,l,r);
        else{append(y,l,b.left-1);append(y,b.right+1,r);}
      });
    }else throw Error('未知选区操作');
    if(!runs.length)return null;
    const result={left,right,top:runs[0][0],bottom:runs.at(-1)[0]};
    if(count!==size(result))result.runs=runs;
    return result;
  }

  // Stroke only exterior edges and holes. A shared edge is not a border.
  function outline(ctx,a,s,k){
    const byRow=new Map();
    for(const v of a.runs){
      if(!byRow.has(v[0]))byRow.set(v[0],[]);
      byRow.get(v[0]).push(v);
    }
    ctx.beginPath();
    function line(x,y,x1,y1){ctx.moveTo(x*s,y*s);ctx.lineTo(x1*s,y1*s);}
    function horizontal(row,edge,other){
      let j=0;
      for(const [,l,r]of row){
        let x=l;
        while(j<other.length&&other[j][2]<x)j++;
        for(let i=j;i<other.length&&other[i][1]<=r;i++){
          const [,u,v]=other[i];
          if(x<u)line(x,edge,u,edge);
          x=Math.max(x,v+1);
        }
        if(x<=r)line(x,edge,r+1,edge);
      }
    }
    ctx.fillStyle='#ffca5234';
    for(const [y,row] of byRow){
      for(const [,l,r] of row){
        ctx.fillRect(l*s,y*s,(r-l+1)*s,s);
        line(l,y,l,y+1);line(r+1,y,r+1,y+1);
      }
      horizontal(row,y,byRow.get(y-1)||[]);
      horizontal(row,y+1,byRow.get(y+1)||[]);
    }
    ctx.lineCap='square';
    ctx.lineWidth=Math.min(3*k,Math.max(k,s*.65));ctx.strokeStyle='#402918';ctx.stroke();
    ctx.lineWidth=Math.min(1.65*k,Math.max(.7*k,s*.38));ctx.strokeStyle='#ffda80';ctx.stroke();
  }
  return Object.freeze({rect,box,key,size,first,valid,contains,each,combine,outline});
})();
