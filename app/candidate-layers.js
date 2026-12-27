// A diagnostic diagram has no link to editing, object selection or a room
// template key. Keep the two sides separate, including same-cell extras.
(() => {
  'use strict';
  const natural=n=>Number.isSafeInteger(n)&&n>=0;
  const key=(col,row,side)=>col+','+row+','+side;
  const inBounds=(b,p)=>natural(p?.col)&&natural(p.row)&&p.col>=b.col&&p.row>=b.row&&
    p.col<b.col+b.width&&p.row<b.row+b.height;
  function verify(c,map){
    const b=c?.bounds;
    if(!b||![b.width,b.height].every(n=>natural(n)&&n>0&&n<=400)||
       ![b.col,b.row].every(n=>natural(n)&&n<1000)||
       map&&(b.col+b.width>map.width||b.row+b.height>map.height)||
       !Array.isArray(c.drawing)||c.drawing.length!==b.height||
       !Array.isArray(c.differences)||c.differences.length>8||
       ![c.total,c.matched,c.gap_extras,c.shared_extras].every(natural))return null;
    const changes=new Map(),sides=[0,0];
    for(const d of c.differences){
      if(!inBounds(b,d)||!['front','inner'].includes(d.layer))return null;
      const k=key(d.col,d.row,Number(d.layer==='inner'));
      if(changes.has(k))return null;
      changes.set(k,d);
    }
    let shared=0,gaps=0,different=0,first;
    for(const [y,line] of c.drawing.entries()){
      if(typeof line!=='string'||line.length!==b.width*2||!/^[+!~.]+$/.test(line))return null;
      for(let i=0;i<line.length;i++){
        const side=i%2,mark=line[i],col=b.col+(i>>1),row=b.row+y;
        if(mark==='!'){
          if(!changes.has(key(col,row,side)))return null;
          different++;
        }else if(mark==='+'){
          first??={col,row};
          sides[side]++;
        }else if(mark==='~'){
          if(['!','+'].includes(line[i^1]))shared++;
          else gaps++;
        }
        if(map){
          const id=map.tiles[row*map.width+col]?.[side];
          if(!natural(id)||id>65535||mark!=='!'&&(mark==='.')!==(id===65535))return null;
          if(mark==='!'&&changes.get(key(col,row,side)).actual_id!==(id===65535?null:id))return null;
        }
      }
    }
    if(!first||sides[0]+sides[1]!==c.matched||different!==changes.size||c.total!==c.matched+different||
      shared!==c.shared_extras||gaps!==c.gap_extras)return null;
    return {sides,shared,gaps,changes,start:c.differences[0]||first};
  }

  function draw(host,c,proof,{objects=[],map,material,title=n=>n,locate,live=false}={}){
    const {bounds:b}=c,{sides,shared,gaps,changes,start}=proof;
    const unit=Math.min(26,Math.floor(2400/Math.max(b.width,b.height)));
    const canvas=document.createElement('canvas');
    canvas.tabIndex=0;
    canvas.className='candidate-grid'+(live?' scan-grid':'');
    canvas.setAttribute('aria-label','候选模板逐格对照，左半前景，右半内层，方向键逐格查看');
    canvas.width=b.width*unit;canvas.height=b.height*unit;
    const positions=new Map();
    for(const o of objects){
      if(!inBounds(b,o))continue;
      const k=(o.row-b.row)*b.width+o.col-b.col;
      if(!positions.has(k))positions.set(k,[]);
      positions.get(k).push(o);
    }
    const backing=document.createElement('canvas');
    backing.width=canvas.width;backing.height=canvas.height;
    const bg=backing.getContext('2d'),ctx=canvas.getContext('2d');
    for(const [y,line] of c.drawing.entries()){
      for(let i=0;i<line.length;i++){
        const ch=line[i];
        bg.fillStyle=ch==='+'?(i%2?'#559cc1':'#d7a253'):ch==='!'?'#f07969':ch==='~'?'#626d7a':'#1b2025';
        bg.fillRect(i*unit/2,y*unit,unit/2-1,unit-1);
        if(ch==='!'&&unit>=10){
          bg.strokeStyle='#441f22';bg.lineWidth=1.5;
          bg.beginPath();bg.moveTo(i*unit/2+1,(y+1)*unit-3);
          bg.lineTo((i+1)*unit/2-2,y*unit+2);bg.stroke();
        }
      }
    }
    for(const pos of positions.keys()){
      bg.beginPath();bg.arc((pos%b.width+.5)*unit,(Math.floor(pos/b.width)+.5)*unit,unit*.19,0,2*Math.PI);
      bg.fillStyle='#d7e0e5';bg.fill();bg.strokeStyle='#1b2025';bg.lineWidth=1.4;bg.stroke();
    }
    const counts=[['前景吻合',sides[0]],['内层吻合',sides[1]],['有差异',changes.size],['同格另有',shared],['留白另有',gaps]];
    host.replaceChildren();
    const legend=document.createElement('div');
    legend.className='candidate-key'+(live?' scan-breakdown':'');
    for(const [label,n] of counts){
      const item=document.createElement('span');item.textContent=label+' '+n;legend.append(item);
    }
    const chart=document.createElement('div');chart.className='sr-chart';chart.append(canvas);
    const foot=document.createElement('div');foot.className='candidate-point';
    const note=document.createElement('small');note.className=live?'scan-cell':'';
    foot.append(note);
    let selected;
    if(locate){
      const btn=document.createElement('button');
      btn.className='btn soft';btn.type='button';btn.textContent='地图定位';
      btn.onclick=()=>locate(selected.col,selected.row);foot.append(btn);
    }
    host.append(legend,chart,foot);
    const describe=(pos,side)=>{
      const ch=c.drawing[pos.row-b.row][(pos.col-b.col)*2+side],label=side?'内层':'前景';
      if(ch==='!'){
        const diff=changes.get(key(pos.col,pos.row,side));
        return label+'差异 '+(diff.actual?title(diff.actual):'空')+'（模板 '+(diff.expected?title(diff.expected):'未知')+'）';
      }
      if(ch==='.')return label+'空';
      const name=map&&material?material(map.tiles[pos.row*map.width+pos.col][side]):'';
      return label+(ch==='+'?'吻合':'未计入')+(name?' '+name:'');
    };
    function point(p){
      if(!inBounds(b,p))return false;
      selected={col:p.col,row:p.row};
      const x=p.col-b.col,y=p.row-b.row;
      ctx.drawImage(backing,0,0);
      ctx.strokeStyle='#fff';ctx.lineWidth=2;
      ctx.strokeRect(x*unit+1,y*unit+1,unit-2,unit-2);
      const entries=positions.get(y*b.width+x)||[];
      const labels=entries.slice(0,4).map(o=>o.name||o.id);
      if(entries.length>labels.length)labels.push('共 '+entries.length+' 条');
      const states={matched:'位置吻合',missing:'未找到',other:'其他对象',elsewhere:'同类异位',duplicate:'同格重复'};
      const details=(c.object_review?.details||[]).filter(d=>d.col===p.col&&d.row===p.row);
      const observations=details.map(d=>(d.name||d.id)+' '+(states[d.state]||'待核对'));
      note.textContent=['('+p.col+', '+p.row+')',describe(p,0),describe(p,1),...(observations.length?observations:labels)].join(' · ');
      return true;
    }
    point(start);
    canvas.onpointermove=canvas.onclick=e=>{
      const rect=canvas.getBoundingClientRect();
      point({col:b.col+Math.floor((e.clientX-rect.left)*b.width/rect.width),
        row:b.row+Math.floor((e.clientY-rect.top)*b.height/rect.height)});
    };
    canvas.onkeydown=e=>{
      const d={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[e.key];
      if(d){e.preventDefault();e.stopPropagation();point({col:selected.col+d[0],row:selected.row+d[1]});}
    };
    return p=>{
      if(!point(p))return;
      canvas.focus({preventScroll:true});
      canvas.scrollIntoView({block:'nearest'});
    };
  }
  window.CTWCandidateLayers=Object.freeze({verify,draw});
})();
