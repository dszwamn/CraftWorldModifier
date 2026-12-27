// One optional spatial filter for a recomputed room operation. Nothing here
// can extend a selection or be fed back into an edit. Cache only the indices
// of report rows whose classification agrees with the native comparison.
(() => {
  'use strict';
  const cache=new WeakMap();
  const int=n=>Number.isSafeInteger(n)&&n>=0;
  const names=['结构目标','同格其他','区内其他','外围一圈','另选目标'];
  const corners=['left','top','right','bottom'];
  const inside=(a,x,y)=>x>=a.left&&x<=a.right&&y>=a.top&&y<=a.bottom;

  function standalone(g,area,width,height,scope){
    const n=g.clear_segments;
    if(!int(n)||!n||n>8192||!Array.isArray(g.steps)||n>g.steps.length||
       !['front','inner','both'].includes(scope))return;
    const marks=new Uint8Array(width*height);
    for(const t of g.steps.slice(0,n)){
      if(!t||!['front','inner'].includes(t.layer)||scope!=='both'&&t.layer!==scope||
         t.target!==65535||!int(t.filter?.only)||t.filter.only>=65535||Object.keys(t.filter).length!==1||
         !corners.every(k=>int(t[k]))||t.left>t.right||t.top>t.bottom||
         !inside(area,t.left,t.top)||!inside(area,t.right,t.bottom))return;
      const bit=t.layer==='front'?1:2;
      for(let y=t.top;y<=t.bottom;y++)for(let x=t.left;x<=t.right;x++){
        const i=y*width+x;
        if(marks[i]&bit)return;
        marks[i]|=bit;
      }
    }
    return marks;
  }

  function verify(r,project,pairedMarks,key){
    const b=r.boundary,g=project.plan.map,p=project.added_room??g?.picked_room,origin=p??g?.room_source;
    if(origin===undefined)return b===undefined&&r.grotto===undefined;
    const grotto=p?.intersection?window.CTWRoomIntersection.retained(r,p.intersection):undefined;
    if(p?.intersection?!grotto:r.grotto!==undefined)return false;
    const a=b?.area,w=r.width,h=r.height;
    if(!origin||!a||b.can_delete!==false||b.ownership_confirmed!==false||
       typeof b.label!=='string'||!b.label||typeof b.template_key!=='string'||
       !/^[a-f0-9]{64}$/.test(b.template_key)||b.template_key!==origin.template_key||
       !int(b.overridden)||!Array.isArray(b.counts)||b.counts.length!==5||!b.counts.every(int)||
       !corners.every(k=>int(a[k]))||a.left>a.right||a.top>a.bottom||a.right>=w||a.bottom>=h||
       p&&(g?.room_source!==undefined||b.label!==p.label||corners.some(k=>a[k]!==p.selection.area[k]))||
       project.plan.objects&&(project.plan.objects.width!==w||project.plan.objects.height!==h))return false;
    const marks=p?pairedMarks:standalone(g,a,w,h,origin.scope);
    if(!marks||marks.length!==w*h)return false;
    const selected=r.object_targets||[],targets=new Set(selected.map(key));
    const changes=r.objects?.ok?r.objects.rows.filter(o=>!targets.has(key(o))):[];
    const counts=names.map(()=>0),rows=[];
    let active=0,needed=0,initial=0;
    for(const m of marks)initial+=(m&1)+((m>>1)&1);
    const inWindow=(x,y)=>x>=0&&y>=0&&x<w&&y<h&&x>=a.left-1&&x<=a.right+1&&y>=a.top-1&&y<=a.bottom+1;
    const zone=(x,y)=>marks[y*w+x]?1:inside(a,x,y)?2:3;
    const add=(k,status,i,z)=>{
      counts[z]++;
      if(status!==0&&status!==4)needed++;
      rows.push([k,status,i,z]);
    };
    for(const [i,o] of selected.entries()){
      if(p){
        if(!inside(a,o.col,o.row))return false;
        marks[o.row*w+o.col]|=4;
        add(7,o.status,i,0);
      }else if(inWindow(o.col,o.row))add(7,o.status,i,4);
    }
    for(const [i,[k,s,pos,from,to]] of r.layers.entries()){
      const x=pos%w,y=Math.floor(pos/w);
      if(!inWindow(x,y))continue;
      if(s===4)add(k,s,i,zone(x,y));
      else if(k<2&&(marks[pos]&(1<<k))&&from&&to===0){active++;add(k,s,i,0);}
      else add(k,s,i,4);
    }
    changes.forEach((o,i)=>{
      if(inWindow(o.col,o.row))add(7,4,selected.length+i,zone(o.col,o.row));
    });
    if(initial-active!==b.overridden||counts.some((n,i)=>n!==b.counts[i])||
       p&&(b.overridden||counts[4])||b.overridden&&g.steps.length===g.clear_segments)return false;
    const other=counts[1]+counts[2]+counts[3];
    // Surface mismatches and unplanned local changes before successful rows.
    const rank=([,s])=>s===0?2:s===4?1:0;
    rows.sort((a,b)=>rank(a)-rank(b)||a[3]-b[3]);
    const summary=[b.label+' · '+a.left+','+a.top+' 至 '+a.right+','+a.bottom,
      '按图层和同类同格对象组计数。外围一圈含四角，仅供对照，未确认归属。'];
    if(b.overridden)summary.push('后续操作覆盖了原清空组的 '+b.overridden+' 层，以最终方案为准。');
    if(grotto)summary.push('另有洞穴保留层 '+grotto.rows.length+' 层，变化 '+grotto.changed+' 层。');
    if(!r.objects?.ok)summary.push('对象未核对。'+(r.objects?.error||''));
    else if(r.objects.rooms_changed)summary.push('结构登记有变化，请另查结构复核。');
    cache.set(r,{rows,counts,needed,other,grotto,summary:summary.join(' ')});
    return true;
  }
  window.CTWRoomBoundary=Object.freeze({verify,get:report=>cache.get(report),names:Object.freeze(names)});
})();
