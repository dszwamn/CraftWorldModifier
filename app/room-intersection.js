// Compare the two-side diagram with the visible portal and the exported
// strokes. Only the native reader can resolve template material identities.
(() => {
  'use strict';
  const nat=v=>Number.isSafeInteger(v)&&v>=0;
  const hash=v=>typeof v==='string'&&/^[0-9a-f]{64}$/.test(v);
  const coords=['left','right','top','bottom'];
  const keys=['absent','area','can_delete','displaced','drawing','exterior','file','grotto_layers',
    'ownership_confirmed','portal_key','portal_only','registration','retained','revision','template_sha256'];
  const rect=b=>({left:b.col,right:b.col+b.width-1,top:b.row,bottom:b.row+b.height-1});
  const touches=(a,b)=>a.left<=b.right&&b.left<=a.right&&a.top<=b.bottom&&b.top<=a.bottom;
  const inside=(a,x,y)=>a.left<=x&&x<=a.right&&a.top<=y&&y<=a.bottom;
  const portal=ch=>ch==='p'||ch==='d';

  function audit(e,key,index,target,width,height,visit){
    const a=e?.area;
    if(!a||Object.keys(e).length!==keys.length||Object.keys(a).length!==4||
       !coords.every(k=>nat(a[k]))||a.right<a.left||a.bottom<a.top||
       a.right>=width||a.bottom>=height||a.right-a.left>=400||a.bottom-a.top>=400||
       !hash(key)||key!==e.portal_key||!hash(e.template_sha256)||!hash(e.revision)||
       e.ownership_confirmed!==false||e.can_delete!==false||!nat(e.registration)||
       e.registration>=512||e.registration===index||typeof e.file!=='string'||!/^grotto[0-9]{2}\.map$/.test(e.file)||
       !Array.isArray(e.drawing)||e.drawing.length!==a.bottom-a.top+1||
       ![e.displaced,e.portal_only,e.absent,e.retained,e.exterior,e.grotto_layers].every(nat))return false;
    const counts={p:0,d:0,g:0,e:0,'.':0};
    let exterior=0;
    for(const [dy,row] of e.drawing.entries()){
      if(typeof row!=='string'||row.length!==2*(a.right-a.left+1)||!/^[pdge.]+$/.test(row))return false;
      const y=a.top+dy;
      for(let i=0;i<row.length;i++){
        const x=a.left+(i>>1),ch=row[i],within=inside(target,x,y);
        if(!within&&(portal(ch)||ch==='e')||!visit(x,y,i%2,ch,within))return false;
        if(!within&&ch==='g')exterior++;
        counts[ch]++;
      }
    }
    return counts.g>=50&&counts.d>0&&exterior>0&&e.exterior===exterior&&
      counts.g===e.retained&&counts.d===e.displaced&&counts.p===e.portal_only&&
      counts.e===e.absent&&e.grotto_layers===counts.d+counts.g+counts.e;
  }

  function available(info,room,report,map,protection){
    const e=info?.evidence,blocked=info?.blocked,peer=report.rooms[e?.registration],t=room.template;
    if(!e||!blocked||typeof blocked!=='object'||Array.isArray(blocked)||!peer||peer.kind!==1||room.kind!==0||
       peer.anchors.length||t.kind!=='segments'||!nat(t.variant)||!['portal.map','primal_portal.map'].includes(t.file))return;
    const b=room.bounds,target=rect(b),a=rect(peer.bounds),records=room.anchors.map(i=>report.objects[i]);
    const primary=t.file.slice(0,-4);
    if(!records.some(o=>o.id===primary)||records.some(o=>o.id!==primary&&o.id!=='prison_door')||
       coords.some(k=>a[k]!==e.area?.[k])||report.rooms.some(r=>r!==room&&r!==peer&&
       (touches(rect(r.bounds),a)||touches(rect(r.bounds),target)))||
       peer.members.some(i=>/^stone_eater_cave[1-5]?$/.test(report.objects[i].id)))return;
    // Removing the area veto must not remove a file-level veto.
    if(Object.entries(blocked).some(([id,reason])=>!records.some(o=>String(o.serial)===id)||
       typeof reason!=='string'||!reason||reason!==protection[id]))return;
    for(const o of records){
      const overlap=inside(a,o.col,o.row);
      if(overlap!==o.rooms.includes(peer.index)||o.rooms.length!==1+Number(overlap))return;
      if(protection[o.serial]!== (blocked[o.serial]??(overlap?'重叠登记，结构副本保留该记录':undefined)))return;
    }
    if(!audit(e,room.template_key,room.index,target,map.width,map.height,(x,y,side,ch,within)=>{
      const id=map.tiles[y*map.width+x]?.[side];
      const selected=within&&!!(Number(t.layers[y-b.row][x-b.col])&(1<<side));
      return nat(id)&&id<=65535&&selected===portal(ch)&&
        (ch==='.'||((id===65535)===(ch==='e')));
    }))return;
    return info;
  }

  function paired(room,width,height,marks,kept){
    const s=room.selection;
    if(!/^(primal_)?portal\.map · 组合 [0-9]+$/.test(room.label)||s.overlap!==0)return false;
    return audit(room.intersection,room.template_key,s.registration,s.area,width,height,(x,y,side,ch)=>{
      const pos=y*width+x,allowed=room.scope==='both'||room.scope===(side?'inner':'front');
      return !!(marks[pos]&(1<<side))===(portal(ch)&&allowed&&!kept.has(pos));
    });
  }
  // The keys of JSON objects can arrive in a different order over IPC.
  function same(a,b){
    if(!a||!b)return a===undefined&&b===undefined;
    return keys.every(k=>k==='area'?coords.every(c=>a.area?.[c]===b.area?.[c]):
      k==='drawing'?a.drawing?.length===b.drawing?.length&&a.drawing.every((line,i)=>line===b.drawing[i]):a[k]===b[k]);
  }
  function summary(e){
    return '洞穴 #'+(e.registration+1)+' · 保留 '+e.retained+' 层（门外 '+e.exterior+' 层），原有 '+e.absent+' 层为空。';
  }
  // The comparison's ordinary layer rows omit unchanged sides. Cross-check
  // every reported cave-side change; an unchanged row must have no delta.
  function retained(r,e){
    if(!Array.isArray(r.grotto)||r.grotto.length!==e.retained)return;
    const a=e.area,changes=new Map(),counts=[0,0,0];
    for(const row of r.layers){
      const [side,,pos]=row;
      if(side<2&&inside(a,pos%r.width,Math.floor(pos/r.width)))changes.set(2*pos+side,row);
    }
    const rows=[];
    for(const [dy,line] of e.drawing.entries())for(let dx=0;dx<line.length;dx++){
      if(line[dx]!=='g')continue;
      const v=r.grotto[rows.length],pos=(a.top+dy)*r.width+a.left+(dx>>1),side=dx%2;
      if(!Array.isArray(v)||v.length!==4||!v.every(nat)||v[0]!==side||v[1]!==pos||
         !v[2]||v[2]>=r.materials.length||v[3]>=r.materials.length)return;
      const delta=changes.get(pos*2+side),state=v[2]===v[3]?0:v[3]===0?1:2;
      if(state===0?!!delta:!delta||delta[1]!==4||delta[3]!==v[2]||delta[4]!==v[2]||delta[5]!==v[3])return;
      counts[state]++;
      rows.push([side,state,pos,v[2],v[3]]);
    }
    if(rows.length!==r.grotto.length)return;
    rows.sort((a,b)=>Number(a[1]===0)-Number(b[1]===0));
    return {rows,counts,registration:e.registration,changed:counts[1]+counts[2]};
  }
  function diagram(host,e,map,material,objects,view=null){
    const a=e.area,w=a.right-a.left+1,h=a.bottom-a.top+1,unit=Math.min(24,Math.floor(2400/Math.max(w,h)));
    const colors=view?.colors||{d:'#d7a253',p:'#559cc1',g:'#66c7a5',e:'#555f6b','.':'#1b2025'};
    const names=view?.names||{d:'主门材质',p:'仅主门',g:'保留洞穴',e:'原已空缺','.':'不计入'};
    const canvas=document.createElement('canvas'),ctx=canvas.getContext('2d');
    canvas.width=w*unit;canvas.height=h*unit;canvas.tabIndex=0;canvas.className='candidate-grid';
    canvas.setAttribute('aria-label',(view?'核对清空范围':'重叠图层')+'，左半前景，右半内层。用方向键逐格查看');
    const legend=document.createElement('div');legend.className='sr-cross-key';
    for(const [k,n] of view?.legend||[['d',e.displaced],['p',e.portal_only],['g',e.retained],['e',e.absent]]){
      const item=document.createElement('span');item.style.setProperty('--swatch',colors[k]);
      item.textContent=names[k]+' '+n;legend.append(item);
    }
    const rows=new Map();
    for(const o of objects){
      const i=(o.row-a.top)*w+o.col-a.left;
      if(!rows.has(i))rows.set(i,[]);
      rows.get(i).push(o.name||o.id);
    }
    const chart=document.createElement('div'),note=document.createElement('small');
    chart.className='sr-chart';chart.append(canvas);
    host.replaceChildren(legend,chart,note);
    const background=document.createElement('canvas'),bg=background.getContext('2d');
    background.width=canvas.width;background.height=canvas.height;
    for(const [y,line] of e.drawing.entries()){
      for(let i=0;i<line.length;i++){
        bg.fillStyle=colors[line[i]];bg.fillRect(i*unit/2,y*unit,unit/2-1,unit-1);
      }
    }
    for(const i of rows.keys()){
      bg.beginPath();bg.arc((i%w+.5)*unit,(Math.floor(i/w)+.5)*unit,unit*.2,0,Math.PI*2);
      bg.fillStyle='#fff';bg.fill();bg.strokeStyle='#111';bg.stroke();
    }
    let x=0,y=0;
    function point(col,row){
      if(col<0||col>=w||row<0||row>=h)return;
      x=col;y=row;
      ctx.drawImage(background,0,0);ctx.strokeStyle='#fff';ctx.lineWidth=2;
      ctx.strokeRect(x*unit+1,y*unit+1,unit-2,unit-2);
      const pair=map.tiles[(y+a.top)*map.width+x+a.left];
      const parts=pair.map((id,i)=>(i?'内层 ':'前景 ')+material(id)+'（'+names[e.drawing[y][x*2+i]]+'）');
      note.textContent=['('+(x+a.left)+', '+(y+a.top)+')',...parts,...(rows.get(y*w+x)||[])].join(' · ');
      if(view)view.locator.dataset.srLocate=(x+a.left)+','+(y+a.top);
    }
    const first=rows.keys().next().value??0;
    point(first%w,Math.floor(first/w));
    canvas.onpointermove=canvas.onclick=ev=>{
      const r=canvas.getBoundingClientRect();
      point(Math.floor(w*(ev.clientX-r.left)/r.width),Math.floor(h*(ev.clientY-r.top)/r.height));
    };
    canvas.onkeydown=ev=>{
      const d={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[ev.key];
      if(d){ev.preventDefault();ev.stopPropagation();point(x+d[0],y+d[1]);}
    };
  }
  window.CTWRoomIntersection=Object.freeze({available,paired,same,summary,diagram,retained});
})();
