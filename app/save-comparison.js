// Compare a later, explicitly selected file with a recomputed save project.
// Changes and the selected cave's protected sides use zero-based grid positions.
(() => {
  'use strict';
  const kinds=['前景','内层','水位','探索','库存','科技','任务','对象','世界事件','居民','基础属性'];
  const labels=['符合方案','与原值相同','其他值','缺少记录','清单外变化','记录有异'];
  const recordMismatch=5;
  const ok=n=>Number.isSafeInteger(n)&&n>=0;
  const sum=a=>a.reduce((x,y)=>x+y,0);
  const tab=()=>Array.from({length:6},()=>[0,0,0,0,0]);
  const status=(a,b,c)=>a===b?(a===c?-1:4):c==null?3:b===c?0:a===c?1:2;
  const validPair=(a,k)=>a===null||(Array.isArray(a)&&a.length===2&&ok(a[0])&&Number.isFinite(a[1])&&
    (k===5?a[0]<=2&&a[1]>=-0.001&&a[1]<=1.001:a[0]<=2e9&&a[1]===0));
  const code=v=>v===null?null:JSON.stringify(v);

  // Build an independent ledger from each reviewed slot. Verify every
  // per-resident balance and the joint result before displaying the project.
  function residents(plan,file,sha256){
    const docs=plan.residents===undefined?[]:plan.residents;
    if(!Array.isArray(docs)||docs.length>4096||(!docs.length&&plan.residents!==undefined))return null;
    const people=new Set(),fields=new Map(),pool=new Map();
    const key=s=>typeof s==='string'&&/^[a-zA-Z0-9_.-]{1,127}$/.test(s);
    const valid=n=>ok(n)&&n<=2_000_000_000;
    const slots=['helmet','boots','armor','pick','axe','weapon','item_1','item_2'];
    let length_delta;
    for(const d of docs){
      const gear=d?.equipment===undefined?[]:d.equipment,inventory=d?.inventory===undefined?[]:d.inventory;
      if(!Array.isArray(d?.changes)||!Array.isArray(gear)||!Array.isArray(inventory)||
        !ok(d.serial)||people.has(d.serial)||d.serial>0xffffffff||d.file!==file||d.source_sha256!==sha256||
        !/^[a-f0-9]{64}$/.test(d.copy_sha256)||d.copy_sha256===sha256||d.changes.length>32||
        !d.changes.length&&!gear.length)return null;
      people.add(d.serial);
      let size=0,changedList=false;
      for(const c of d.changes){
        const id=d.serial+'/skill/'+c?.id;
        if(!key(c?.id)||fields.has(id)||c.before===c.after||
          c.before!==null&&(!Number.isFinite(c.before)||c.before<0||c.before>1e6)||
          (c.after===null?c.requested!==null:
            !Number.isFinite(c.requested)||c.requested<0||c.requested>100000||Math.fround(c.requested)!==c.after||
            c.after===0&&c.requested!==0))return null;
        if(c.before===null||c.after===null){
          size+=(c.before===null?1:-1)*(13+c.id.length);
          changedList=true;
        }
        fields.set(id,[c.before??'',c.after??'']);
      }
      const balance=new Map();
      for(const g of gear){
        const id=d.serial+'/equipment/'+g?.key;
        if(!slots.includes(g?.key)||fields.has(id)||g.before===g.after||
          ![g.before,g.after].every(v=>v===null||key(v)))return null;
        fields.set(id,[g.before||'',g.after||'']);
        for(const [name,delta] of [[g.before,1],[g.after,-1]]){
          if(!name)continue;
          size-=name.length*delta;
          balance.set(name,(balance.get(name)||0)+delta);
        }
      }
      const ids=[...balance].filter(([,n])=>n).map(([k])=>k).sort();
      const flex=size!==0||changedList;
      if(d.format!==(flex?'ctw-resident-copy/3':gear.length?'ctw-resident-copy/2':'ctw-resident-copy/1')||
        d.length_delta!==(flex?size:undefined)||inventory.length!==ids.length)return null;
      if(flex)length_delta=(length_delta??0)+size;
      for(const [i,q] of inventory.entries()){
        if(q?.id!==ids[i]||!valid(q.before)||!valid(q.after)||q.after-q.before!==balance.get(q.id))return null;
        const total=pool.get(q.id)||{id:q.id,before:q.before,after:q.before};
        if(total.before!==q.before)return null;
        total.after+=q.after-q.before;pool.set(q.id,total);
      }
    }
    if(pool.size&&plan.inventory){
      if(!Array.isArray(plan.inventory.entries)||plan.inventory.entries.some(e=>!e?.id||typeof e.id!=='string'||pool.has(e.id.toLowerCase())))return null;
    }
    const stock=[...pool.values()].filter(q=>q.before!==q.after).sort((a,b)=>a.id<b.id?-1:a.id>b.id?1:0);
    if(!stock.every(q=>valid(q.after)))return null;
    return {fields,stock,length_delta};
  }
  const objectKey=o=>o.id+'@'+o.col+','+o.row;
  // A selection indexes the original, ordered fixed records. Rebuild the
  // projection locally before passing it to Rust for digest and file checks.
  function objectPlan(doc,sha256){
    const p=doc?.projection,sel=doc?.selected,all=doc?.before;
    if(doc?.format!=='ctw-save-object-plan/1'||doc.source_sha256!==sha256||
      doc.read_only!==true||doc.executed!==false||!ok(doc.captured_ms)||!doc.captured_ms||
      typeof doc.sha256!=='string'||!/^[0-9a-f]{64}$/.test(doc.sha256)||
      ![doc.width,doc.height].every(n=>ok(n)&&n>0&&n<=1000)||doc.width*doc.height>200000||
      ![doc.outside,doc.moving].every(ok)||!Array.isArray(all)||all.length+doc.outside+doc.moving>20000||
      !Array.isArray(sel)||!sel.length||sel.length>512||!sel.every((n,i)=>ok(n)&&n<all.length&&(!i||sel[i-1]<n))||
      !all.every(o=>typeof o?.id==='string'&&o.id.trim()&&o.id.length<=128&&
        !['dwarf_ghost','goblin_airship','alien_spaceshuttle'].includes(o.id)&&ok(o.col)&&o.col<doc.width&&ok(o.row)&&o.row<doc.height)||
      p?.action?.kind!=='remove'||Object.keys(p.action).length!==1||!Array.isArray(p.copies)||p.copies.length)return null;
    const selected=new Set(sel),source=sel.map(i=>all[i]),area=p.area;
    const x=source.map(o=>o.col),y=source.map(o=>o.row);
    if(!area||area.left!==Math.min(...x)||area.right!==Math.max(...x)||area.top!==Math.min(...y)||area.bottom!==Math.max(...y))return null;
    const cell=o=>o.row*doc.width+o.col,cells=new Set(source.map(cell));
    const expected=[],shared=[],targets=new Map();
    let inside=0;
    for(const o of source)targets.set(objectKey(o),{...o,before:0,expected:0});
    for(const [i,o] of all.entries()){
      const target=targets.get(objectKey(o));
      if(target)target.before++;
      if(selected.has(i))continue;
      expected.push(o);
      if(target)target.expected++;
      if(cells.has(cell(o)))shared.push(o);
      if(o.col>=area.left&&o.col<=area.right&&o.row>=area.top&&o.row<=area.bottom)inside++;
    }
    const same=(a,b)=>Array.isArray(a)&&a.length===b.length&&b.every((v,i)=>
      a[i]?.id===v.id&&a[i].col===v.col&&a[i].row===v.row);
    if(!same(p.source,source)||!same(p.expected,expected)||!same(p.shared_cells,shared)||
      p.unselected_inside!==inside||p.unselected_outside!==expected.length-inside)return null;
    return {targets,retained:expected.length+doc.outside+doc.moving,shared:shared.length};
  }
  function pairedRoom(plan,projection,added){
    const g=plan.map,b=added===undefined?g?.picked_room:added;
    if(b===undefined)return true;
    const mode=added===undefined?'joint':added?.mode;
    const layers=mode==='layers',objects=mode==='objects';
    const doc=plan.objects,s=b?.selection,a=s?.area;
    const width=added===undefined?doc?.width:b?.width,height=added===undefined?doc?.height:b?.height;
    if(!['joint','layers','objects'].includes(mode)||!b||
      ![width,height].every(n=>ok(n)&&n>0&&n<=1000)||width*height>200000||
      (layers?doc!==undefined||b.object_sha256!==null:
         !doc||doc.width!==width||doc.height!==height||b.object_sha256!==doc.sha256))return false;
    const picked=doc?.selected.length||0;
    if(!(typeof b.template_key==='string'&&/^[a-f0-9]{64}$/.test(b.template_key)&&
      b.ownership_confirmed===false&&b.can_delete===false&&typeof b.label==='string'&&b.label.length>0&&
      ['front','inner','both'].includes(b.scope)&&s?.scope===b.scope&&
      [s.front,s.inner,s.registration,s.anchors_kept,s.unselected,s.overlap,s.occupied,b.released_layers].every(ok)&&
      s.registration<512&&
      a&&[a.left,a.top,a.right,a.bottom].every(ok)&&a.left<=a.right&&a.top<=a.bottom&&
      a.right<width&&a.bottom<height&&b.released_layers<=picked*2&&
      s.anchors_kept+picked>0&&s.anchors_kept+picked<=(doc?.before.length??20000)))return false;
    if(objects){
      if(g!==null||b.scope!=='both'||s.front||s.inner||s.overlap||s.occupied||b.released_layers)return false;
    }else if(!g||s.front!==g.front||s.inner!==g.inner||g.water!==0||g.explored!==0||
      g.blocked!==null||!ok(g.cells)||!Array.isArray(g.steps)||g.steps.length!==g.clear_segments||
      !g.steps.length||g.steps.length>8192)return false;
    // Rebuild the marked layers before importing a bound draft. Rust also
    // checks the template, adjacent rooms and the original material per cell.
    const size=(a.right-a.left+1)*(a.bottom-a.top+1);
    if(s.front+s.inner+s.overlap+s.occupied>size*(b.scope==='both'?2:1)||
       s.unselected>(objects?2*size:b.scope==='both'?0:size))return false;
    const position=o=>o.row*width+o.col,chosen=new Set(),kept=new Set(),keys=new Set();
    for(const o of doc?.projection.source||[]){
      if(o.col<a.left||o.col>a.right||o.row<a.top||o.row>a.bottom||keys.has(objectKey(o))||
         added!==undefined&&chosen.has(position(o)))return false;
      chosen.add(position(o));keys.add(objectKey(o));
    }
    for(const o of doc?.projection.expected||[]){
      if(keys.has(objectKey(o))||added!==undefined&&chosen.has(position(o)))return false;
      kept.add(position(o));
    }
    const marks=new Uint8Array(width*height);
    let cells=0,front=0,inner=0,released=0;
    for(const t of g?.steps||[]){
      if(!t||!['front','inner'].includes(t.layer)||b.scope!=='both'&&t.layer!==b.scope||
         t.target!==65535||!ok(t.filter?.only)||t.filter.only>=65535||Object.keys(t.filter).length!==1||
         ![t.left,t.top,t.right,t.bottom].every(ok)||t.left>t.right||t.top>t.bottom||
         t.left<a.left||t.right>a.right||t.top<a.top||t.bottom>a.bottom)return false;
      const bit=t.layer==='front'?1:2;
      for(let y=t.top;y<=t.bottom;y++)for(let x=t.left;x<=t.right;x++){
        const i=y*width+x;
        if(kept.has(i)||(marks[i]&bit))return false;
        if(!marks[i])cells++;
        marks[i]|=bit;
        if(bit===1)front++;else inner++;
        if(chosen.has(i))released++;
      }
    }
    if(cells!==(g?.cells??0)||front!==s.front||inner!==s.inner||released!==b.released_layers)return false;
    if(b.intersection!==undefined&&(mode!=='joint'||!window.CTWRoomIntersection.paired(b,width,height,marks,kept)))return false;
    if(projection)projection.marks=marks;
    return true;
  }
  function joint(p,projection){
    if(!window.CTWSaveBasics.valid(p.plan))return false;
    const checked=residents(p.plan,p.file,p.source_sha256);
    const gold=p.plan.basics?.some(e=>e.field==='gold');
    if(!checked||checked.stock.length+(p.plan.inventory?.changed||0)+Number(!!gold)>p.total_inventory||
      gold&&checked.stock.some(row=>row.id.toLowerCase()==='money'))return false;
    let delta=checked.length_delta;
    const doc=p.plan.objects,proof=p.object_removal;
    if(doc!==undefined){
      const selection=objectPlan(doc,p.source_sha256);
      if(!selection||doc.width*doc.height!==p.tiles||proof?.removed!==doc.selected.length||
        proof.retained!==selection.retained||!ok(proof.same_cell_kept)||proof.same_cell_kept<selection.shared||
        proof.same_cell_kept>selection.shared+doc.moving||proof.same_cell_kept>proof.retained||
        !ok(proof.removed_bytes)||proof.removed_bytes<proof.removed*96||
        !ok(proof.rewritten_bytes)||proof.rewritten_bytes<1+proof.relocated_links||proof.rewritten_bytes>4+4*proof.relocated_links||
        proof.removed_bytes+proof.rewritten_bytes>p.changed_bytes||
        !ok(proof.relocated_links)||proof.ownership_confirmed!==false||proof.can_delete!==false)return false;
      delta=(delta??0)-proof.removed_bytes;
    }else if(proof!==undefined)return false;
    if(p.added_room!==undefined){
      const a=p.added_room;
      if(!a||p.plan.basics||p.plan.map?.picked_room!==undefined||p.plan.inventory!==null||p.plan.technology.length||
        p.plan.residents?.length||a.same_world_confirmed!==false||!ok(a.source_ms)||!ok(a.earlier_ms)||
         !a.earlier_ms||a.source_ms<=a.earlier_ms||doc&&a.source_ms!==doc.captured_ms||
         a.width*a.height!==p.tiles||a.mode==='layers'&&p.plan.map?.candidate_sha256!==p.copy_sha256||
        typeof a.earlier_sha256!=='string'||!/^[a-f0-9]{64}$/.test(a.earlier_sha256)||
        a.earlier_sha256===p.source_sha256)return false;
    }
    if(p.length_delta!==delta||!pairedRoom(p.plan,projection,p.added_room))return false;
    const rows=p.resident_stock;
    return !checked.fields.size?rows===undefined:Array.isArray(rows)&&rows.length===checked.stock.length&&
      checked.stock.every(({id,before,after},i)=>rows[i]?.id===id&&rows[i].before===before&&rows[i].after===after);
  }
  function objectsMatch(r,p,direct=false){
    const doc=p.plan.objects,diff=r.objects,rows=r.object_targets;
    if(direct&&p.added_room?.mode==='layers'&&!diff?.ok)return false;
    if(doc===undefined)return rows===undefined&&(!direct||!diff?.ok||!diff.rooms_changed&&!diff.rows.length);
    const selection=objectPlan(doc,p.source_sha256);
    if(!selection||!diff||doc.width!==r.width||doc.height!==r.height||
      !Array.isArray(rows)||rows.length!==selection.targets.size)return false;
    if(diff.ok&&diff.before_count!==selection.retained+doc.selected.length)return false;
    const changed=new Map(diff.ok?diff.rows.map(o=>[objectKey(o),o]):[]),seen=new Set();
    const earlier=new Map(),later=new Map();
    for(const [key,row] of changed){
      for(const id of row.before)earlier.set(id,key);
      for(const id of row.after)later.set(id,key);
    }
    if(direct&&(!diff.ok||diff.rooms_changed||diff.removed!==doc.selected.length||
      diff.added||diff.renumbered||diff.marker_changes||changed.size!==rows.length))return false;
    for(const o of rows){
      if(typeof o?.id!=='string'||typeof o.name!=='string'||!ok(o.col)||!ok(o.row))return false;
      const key=objectKey(o),want=selection.targets.get(key),delta=changed.get(key);
      if(!want||o.before!==want.before||o.expected!==want.expected||
        delta&&delta.before.length!==want.before||o.actual!==(diff.ok?(delta?.after.length??want.before):null))return false;
      const ordered=(a,n)=>Array.isArray(a)&&a.length===n&&a.every((v,i)=>ok(v)&&v>0&&v<4294967295&&(!i||v>a[i-1]));
      const same=(a,b)=>a.length===b.length&&a.every((v,i)=>v===b[i]);
      if(!ordered(o.original_serials,want.before)||!ordered(o.kept_serials,want.expected))return false;
      const originals=new Set(o.original_serials);
      if(o.kept_serials.some(v=>!originals.has(v))||delta&&!same(delta.before,o.original_serials))return false;
      const displaced=[];
      for(const id of originals){
        if(seen.has(id)||earlier.has(id)&&earlier.get(id)!==key)return false;
        seen.add(id);
        if(later.has(id)&&later.get(id)!==key){
          if(!delta)return false;
          displaced.push(id);
        }
      }
      const alerts=o.record_alerts;
      if(alerts!==undefined){
        if(!diff.ok||!alerts||Object.keys(alerts).length!==3)return false;
        for(const list of [alerts.reused,alerts.elsewhere,alerts.repeated]){
          if(!Array.isArray(list)||list.length>originals.size||
             !list.every((v,i)=>originals.has(v)&&(!i||list[i-1]<v)))return false;
        }
        const repeated=new Set(alerts.repeated),present=new Set(delta?.after??o.original_serials);
        const changedMarkers=new Set(delta?.changed_markers||[]);
        if(!alerts.reused.length&&!alerts.elsewhere.length&&!alerts.repeated.length||
           !same(alerts.reused,displaced)||alerts.elsewhere.some(id=>repeated.has(id)||present.has(id)&&!changedMarkers.has(id)))return false;
      }else if(displaced.length)return false;
      const countStatus=status(o.before,o.expected,o.actual);
      const reference=countStatus===0?o.kept_serials:o.original_serials;
      const checkRecords=(countStatus===0||countStatus===1)&&
        (alerts||delta?.changed_markers?.length||!same(delta?.after??o.original_serials,reference));
      if(o.status!==(checkRecords?recordMismatch:countStatus))return false;
      if(direct&&(o.status!==0||!delta||!same(delta.after,o.kept_serials)))return false;
      selection.targets.delete(key);
    }
    return !selection.targets.size;
  }
  const personKey=r=>JSON.stringify([r.serial,r.kind,r.key]);
  // Verify the independent before/after roster against the planned fields.
  // A missing person is distinct from an empty skill or equipment slot.
  function rosterMatches(data,targets){
    if(data===undefined)return true;
    if(!window.CTWRosterDelta.valid(data))return false;
    if(!data.ok)return true;
    const rows=new Map(data.changes.map(v=>[personKey(v),v]));
    const identities=new Map(data.changes.filter(v=>v.kind==='identity').map(v=>[v.serial,v]));
    const people=new Map(data.changes.filter(v=>v.kind!=='identity').map(v=>[v.serial,v.name]));
    const value=(k,v)=>k==='equipment'?v?.id??'':v??'';
    for(const t of targets){
      const identity=identities.get(t.serial),change=rows.get(personKey(t));
      if(identity){
        if(t.actual!==null||identity.before?.name!==t.name)return false;
        continue;
      }
      if(t.actual===null||people.has(t.serial)&&people.get(t.serial)!==t.name)return false;
      people.set(t.serial,t.name);
      if(change?value(t.kind,change.before)!==t.before||value(t.kind,change.after)!==t.actual:
         t.before!==t.actual)return false;
    }
    return people.size<=data.matched;
  }
  function peopleMatch(r,p,projection){
    if(!joint(p,projection))return false;
    const {fields}=residents(p.plan,p.file,p.source_sha256);
    const rows=r.residents===undefined?[]:r.residents;
    if(!Array.isArray(rows)||rows.length!==fields.size)return false;
    for(const row of rows){
      const id=row?.serial+'/'+row?.kind+'/'+row?.key;
      const values=fields.get(id);
      if(!values||!ok(row.serial)||typeof row.name!=='string'||row.before!==values[0]||row.expected!==values[1]||
        row.actual!==null&&(row.kind==='skill'?row.actual!==''&&!Number.isFinite(row.actual):typeof row.actual!=='string')||
        row.status!==status(row.before,row.expected,row.actual))return false;
      fields.delete(id);
    }
    return !fields.size&&rosterMatches(r.roster,rows);
  }

  function validate(r,source,preview,digest){
    const project=preview.project,plan=project.plan;
    if(!r?.ok||r.read_only!==true||r.same_world_confirmed!==false||r.original_sha256!==source.sha256||
       r.revision!==preview.revision||r.copy_sha256!==project.copy_sha256||r.sha256!==digest||
       !ok(r.width)||!ok(r.height)||!r.width||!r.height||r.width*r.height!==project.tiles||project.tiles>200000||
       project.added_room&&(r.width!==project.added_room.width||r.height!==project.added_room.height)||
       !Array.isArray(r.materials)||r.materials[0]!==''||!r.materials.every(x=>typeof x==='string')||
       !Array.isArray(r.layers)||!Array.isArray(r.records)||!Array.isArray(r.quests)||
       r.target_cells!==(plan.map?.cells||0))return false;
    const matrix=tab(),seen=new Set(),cells=new Uint8Array(project.tiles);
    const projection={};
    if(!peopleMatch(r,project,projection)||!window.CTWSaveBasics.compare(r,plan))return false;
    const stock=[...(plan.inventory?.entries||[]),...(project.resident_stock||[])];
    const gold=plan.basics?.find(e=>e.field==='gold');
    if(gold)stock.push({...gold,id:'money'});
    const inventory=new Map(stock.map(q=>[q.id.toLowerCase(),q]));
    const technology=new Map(plan.technology.map(q=>[q.id.toLowerCase(),q]));
    if(inventory.size!==stock.length||inventory.size!==(plan.inventory?.changed||0)+(project.resident_stock?.length||0)+Number(!!gold)||technology.size!==plan.technology.length)return false;
    let changed=0;
    for(const row of r.layers){
      if(!Array.isArray(row)||row.length!==6||!row.every(ok))return false;
      const [k,s,i,a,b,c]=row;
      if(k>3||s!==status(a,b,c)||i>=project.tiles||cells[i]&(1<<k))return false;
      // Equal totals alone cannot rule out a shift onto the opposite side
      // or onto a neighbouring block. A planned removal always targets air.
      if(projection.marks&&(!!(projection.marks[i]&(1<<k))!==(s!==4)||
         s!==4&&(!a||b!==0)))return false;
      if(![a,b,c].every(n=>k<=1?n<r.materials.length:k===2?[0,128,129,131,135,143,159].includes(n):n<=1))return false;
      cells[i]|=1<<k;
      if(s!==4&&!(cells[i]&16)){changed++;cells[i]|=16;}
      matrix[k][s]++;
    }
    for(const {kind:k,status:s,id,title,before:a,expected:b,actual:c} of r.records){
      if(![4,5].includes(k)||typeof id!=='string'||!id||typeof title!=='string'||seen.has(k+':'+id)||
        ![a,b,c].every(x=>validPair(x,k))||(a===null)!==(b===null)||!ok(s)||s!==status(code(a),code(b),code(c)))return false;
      const edit=(k===4?inventory:technology).get(id);
      if(s===4?!!edit:!edit||a?.[0]!==edit.before||b?.[0]!==edit.after||
         k===5&&(Math.fround(a[1])!==Math.fround(edit.progress)||b[1]!==Number(edit.after===2)))return false;
      seen.add(k+':'+id);matrix[k][s]++;
    }
    if(r.objects && !window.CTWObjectDelta.valid(r.objects,r.width,r.height)||!objectsMatch(r,project))return false;
    if(r.fields!==undefined&&!window.CTWFieldDelta.valid(r.fields))return false;
    if(r.rooms!==undefined&&!window.CTWRoomDelta.valid(r.rooms,window.CTWRoomDelta.projectGrid(r),r.objects))return false;
    if(!r.quests.every(q=>typeof q?.id==='string'&&q.id&&'before' in q&&'after' in q))return false;
    if(!['front','inner','water','explored'].every((k,i)=>sum(matrix[i].slice(0,4))===(plan.map?.[k]||0)))return false;
    return JSON.stringify(matrix)===JSON.stringify(r.counts)&&changed===r.target_cells&&
      sum(matrix[4].slice(0,4))===inventory.size&&sum(matrix[5].slice(0,4))===plan.technology.length&&
      window.CTWRoomBoundary.verify(r,project,projection.marks,objectKey);
  }

  async function attachment(file,fields,current){
    if(!/\.sav$/i.test(file.name)||file.size<8||file.size>64*1024*1024)throw Error('请选择对应世界的 .sav 文件，大小不能超过 64 MB。');
    if(!globalThis.crypto?.subtle)throw Error('当前环境无法计算文件摘要。');
    const bytes=await file.arrayBuffer();
    if(bytes.byteLength!==file.size)throw Error('文件读取不完整。');
    const raw=await crypto.subtle.digest('SHA-256',bytes);
    const sha256=Array.from(new Uint8Array(raw),n=>n.toString(16).padStart(2,'0')).join('');
    if(!current())return;
    const header=new TextEncoder().encode(JSON.stringify({...fields,sha256}));
    if(header.length>8*1024*1024+32768)throw Error('方案清单过大。');
    const payload=new Uint8Array(4+header.length+bytes.byteLength);
    new DataView(payload.buffer).setUint32(0,header.length,true);
    payload.set(header,4);payload.set(new Uint8Array(bytes),4+header.length);
    return {payload,sha256,name:file.name};
  }

  async function load(file,source,preview,invoke,current){
    const packet=await attachment(file,{source:source.retained?{retained:true}:source,
      plan:preview.project.plan,revision:preview.revision},current);
    if(!packet||!current())return;
    const {payload,sha256}=packet;
    const result=await invoke('review_saved_project',payload);
    if(!current())return;
    if(!validate(result,source,preview,sha256))throw Error(result?.error||'对照结果与当前原档、方案或所选文件不一致。');
    return result;
  }

  function show(host,file,r,escape,back,direct=false,session=null){
    const working=session==='working';
    const boundary=window.CTWRoomBoundary.get(r),zones=window.CTWRoomBoundary.names;
    const cave=boundary?.grotto,caveLabels=['未变','已变空','已换材质'];
    const totals=labels.map((_,i)=>sum(r.counts.map(row=>row[i]??0)));
    const basics=r.basics||[];
    for(const row of basics)totals[row.status]++;
    const targetsPeople=r.residents||[],selectedPeople=new Set(targetsPeople.map(personKey));
    const outsidePeople=r.roster?.ok?r.roster.changes.filter(v=>!selectedPeople.has(personKey(v))):[];
    const people=[...targetsPeople,...outsidePeople.map(v=>({...v,status:4}))];
    for(const row of people)totals[row.status]++;
    const targets=r.object_targets||[],selected=new Map(targets.map(o=>[objectKey(o),o]));
    const changedObjects=r.objects?.ok?r.objects.rows:[];
    const other=changedObjects.filter(o=>!selected.has(objectKey(o)));
    const changes=new Map(changedObjects.map(o=>[objectKey(o),o]));
    const objects=[...targets,...other];
    for(const row of targets)totals[row.status]++;
    const objectInfo=r.objects?.ok?'对象记录 '+r.objects.before_count+' → '+r.objects.after_count+
      ' · 登记 '+r.objects.before_rooms+' → '+r.objects.after_rooms+(r.objects.rooms_changed?'（有变化）':'')+'。':
      '对象未核对'+(r.objects?.error?' · '+r.objects.error:'')+'。';
    const events=r.fields?.ok?r.fields.changes:[];
    const roomInfo=r.rooms&&!r.rooms.ok?'结构未核对 · '+r.rooms.error+'。':'';
    const eventInfo=r.fields?.ok?(r.fields.unresolved?'另有 '+r.fields.unresolved+' 项事件值未解析。':''):
      '事件未核对'+(r.fields?.error?' · '+r.fields.error:'')+'。';
    totals[4]+=r.quests.length+other.length+events.length;
    const summary=working?(direct?'工作档与当前步骤一致':'工作档与备份一致 · 对照全部待应用项'):direct?'导出副本已核对':
      r.sha256===r.copy_sha256?(session?'所选文件与方案结果完全一致':'文件与导出副本完全一致'):
      r.sha256===r.original_sha256?'所选文件与原档完全一致':'按字段对照，文件摘要已变化';
    const need=totals[1]+totals[2]+totals[3]+totals[recordMismatch];
    const visibleLabels=totals[recordMismatch]?labels:labels.slice(0,recordMismatch);
    host.innerHTML=`<div class="sp-line sp-head">
      <strong title="${escape(file.name)}">${escape(file.name)} · ${summary}</strong>
      <button class="btn" id="sc-back">${session?'返回副本槽':'返回方案'}</button></div>
      <div id="sc-totals">${visibleLabels.map((t,n)=>`<span>${t} <b>${totals[n]}</b></span>`).join('')}</div>
      <div class="sp-line sp-filters">
        <select id="sc-state" aria-label="筛选结果" ${direct?'hidden':''}><option value="target">全部目标</option>
          <option value="needed">需核对（${need}）</option>${visibleLabels.map((s,i)=>`<option value="${i}">${s}</option>`).join('')}
          <option value="all">全部变化</option></select>
        ${boundary?`<select id="sc-zone" aria-label="筛选结构范围" hidden>
          <option value="all">全部范围（${boundary.rows.length}）</option>
          <option value="review">需核对与清单外（${boundary.needed+boundary.other}）</option>
          ${zones.map((name,i)=>i===4&&!boundary.counts[i]?'':`<option value="${i}">${name}（${boundary.counts[i]}）</option>`).join('')}
        </select>`:''}
        ${cave?`<select id="sc-cave" aria-label="筛选洞穴保留层" hidden>
          <option value="all">全部保留层（${cave.rows.length}）</option>
          <option value="changed">发生变化（${cave.changed}）</option>
          ${caveLabels.map((name,i)=>`<option value="${i}">${name}（${cave.counts[i]}）</option>`).join('')}
        </select>`:''}
        <select id="sc-kind" aria-label="筛选类别"><option value="all">全部类别</option>
          ${boundary?'<option value="boundary">结构范围</option>':''}
          ${cave?'<option value="grotto">洞穴保留层（'+cave.rows.length+'）</option>':''}
          ${r.rooms?.ok?'<option value="rooms">结构复核（'+r.rooms.rows.length+'）</option>':''}
          ${kinds.map((s,i)=>(i===10?!basics.length:i===9?!people.length:i===7?!targets.length&&(direct||!r.objects?.ok):direct?i>=6:i===8&&!r.fields?.ok)?'':`<option value="${i}">${s}</option>`).join('')}</select>
        <input id="sc-find" type="search" placeholder="名称、标识或坐标 x,y" aria-label="筛选名称、标识或坐标">
        <span id="sc-page"></span><button class="btn" id="sc-prev">上一页</button><button class="btn" id="sc-next">下一页</button>
      </div>
      <div class="sp-scroll"><table class="v2-table ${direct?'sp-direct':''}"><thead><tr>
      <th>类别</th><th>条目或坐标</th><th>原档</th>${working?(direct?'':'<th>方案</th>')+'<th>工作档</th>':direct?'<th>导出副本</th>':'<th>方案</th><th>所选文件</th>'}<th>结果</th>
      </tr></thead><tbody></tbody></table></div>
      <div class="help" id="sc-hint">地图按图层计数。${working?'只核对独立工作档。':session?'请核实所选文件的世界与时间，未验证游戏重进。任务与未选项的变化归入清单外。':direct?'这里只显示导出方案涉及的变化。':'任务、未选对象和事件变化归入清单外。请核实文件来源和时间。'}${escape(objectInfo+eventInfo+roomInfo)}无法确定实例身份或游戏加载结果。</div>`;
    const el=k=>host.querySelector('#sc-'+k);
    if(direct)el('totals').innerHTML=`<span>已核对 <b>${totals[0]}</b> 项</span><span>地图 <b>${r.target_cells}</b> 格</span><span>库存 <b>${r.counts[4][0]}</b> 项</span><span>科技 <b>${r.counts[5][0]}</b> 项</span>`;
    if(targets.length){
      if(direct)el('totals').insertAdjacentHTML('beforeend',`<span>对象 <b>${targets.length}</b> 组</span>`);
      el('hint').textContent+=totals[recordMismatch]?' “记录有异”表示数量相同，但序号或标记需复查。':' 手选对象按同类同格分组，核对数量、序号和标记。';
    }
    if(basics.length&&direct)el('totals').insertAdjacentHTML('beforeend','<span>基础 <b>'+basics.length+'</b> 项</span>');
    if(people.length){
      if(direct)el('totals').insertAdjacentHTML('beforeend',`<span>居民 <b>${people.length}</b> 项</span>`);
      else if(r.roster?.ok)el('hint').textContent+=' 居民清单外变化 '+outsidePeople.length+' 项。';
      else if(!r.roster)el('hint').textContent+=' 仅列清单内的技能与装备。';
    }
    if(!direct&&r.roster?.ok===false)el('hint').textContent+=' 居民清单外变化未核对 · '+r.roster.error;
    const water=n=>n===0?'0（无标记）':n===128?'0（有标记）':(n&31)+'（编码 '+n+'）';
    const cell=(k,n)=>k<=1?r.materials[n]||'空':k===2?water(n):n?'已探索':'未探索';
    const item=(k,v)=>v===null?'无记录':k===4?String(v[0]):
      ['锁定','可研究','已完成'][v[0]]+' · '+Number((v[1]*100).toFixed(4))+'%';
    const quest=window.CTWQuestStateText;
    const contents=(k,i)=>{
      if(k===10){
        const b=basics[i],ui=window.CTWSaveBasics;
        return [b.serial?b.name+' #'+b.serial:'世界',ui.labels[b.field],...[b.before,b.expected,b.actual].map(v=>ui.display(b.field,v))];
      }
      if(k===9){
        const h=people[i];
        if(h.status===4){
          const [person,item,a,b]=window.CTWRosterDelta.values(h,'原档','所选文件');
          return [person,item+(h.key&&h.key!==h.label?' · '+h.key:''),a,'—',b];
        }
        const display=v=>v===null?'未确认':v===''?(h.kind==='skill'?'无此技能':'空槽'):String(v);
        return [h.name+' #'+h.serial,(h.title||(h.kind==='skill'?'技能':'装备'))+' · '+h.key,...[h.before,h.expected,h.actual].map(display)];
      }
      if(k===8){
        const r=events[i],{title,typed}=window.CTWFieldDelta;
        return [title(r.key),r.key,typed(r.before),'—',typed(r.after)];
      }
      if(k===7){
        const o=objects[i],{codes,coord,markerNote}=window.CTWObjectDelta;
        if(i<targets.length){
          const d=changes.get(objectKey(o)),notes=['手选 · '+o.id];
          if(d&&markerNote(d))notes.push(markerNote(d));
          const alerts=o.record_alerts;
          if(!direct&&d&&d.after.length===o.kept_serials.length&&d.after.some((n,i)=>n!==o.kept_serials[i]))notes.push('保留序号变化');
          if(alerts){
            for(const [k,label] of [['reused','原序号在别处'],['elsewhere','原标记在别处'],['repeated','原标记重复']]){
              if(alerts[k].length)notes.push(label+' '+alerts[k].map(id=>'#'+id).join('、'));
            }
          }
          const list=ids=>ids===null?'未确认':ids.length+' 条'+(ids.length?' · '+ids.map(id=>'#'+id).join('、'):'');
          return [o.name+' '+coord(o),notes.join(' · '),list(o.original_serials),list(o.kept_serials),
            list(o.actual===null?null:d?.after??o.original_serials)];
        }
        return [o.name+' '+coord(o),o.id+(o.moving?' · 移动对象':'')+(o.on_map?'':' · 图外'),codes(o.before),markerNote(o)||'—',codes(o.after)];
      }
      if(k===6){
        const q=r.quests[i];
        const what=[['listed','任务栏'],['position','顺序'],['requirements','条件'],['xp','经验'],['rewards','奖励']]
          .filter(([key])=>JSON.stringify(q.before?.[key])!==JSON.stringify(q.after?.[key])).map(v=>v[1]);
        return [q.id,what.join('、'),quest(q.before),'—',quest(q.after)];
      }
      if(k>=4){
        const p=r.records[i];
        return [p.title||p.id,p.title!==p.id?p.id:'',...[p.before,p.expected,p.actual].map(v=>item(k,v))];
      }
      const [,,pos,a,b,c]=r.layers[i];
      return [(pos%r.width)+','+Math.floor(pos/r.width),'',cell(k,a),cell(k,b),cell(k,c)];
    };
    const size=50;
    let page=0,rows=[],rooms=null;
    const table=host.querySelector('table'),head=table.querySelector('thead'),originalHead=head.innerHTML;
    const hint=el('hint').textContent,summaryHTML=el('totals').innerHTML;
    if(boundary&&boundary.needed+boundary.other)el('zone').value='review';
    if(cave&&cave.changed)el('cave').value='changed';
    function paint(){
      el('page').textContent=rows.length+' 条 · '+(page+1)+' / '+Math.max(1,Math.ceil(rows.length/size));
      el('prev').disabled=!page;el('next').disabled=(page+1)*size>=rows.length;
      if(rooms){
        const span=direct?5:6;
        table.querySelector('tbody').innerHTML=rows.slice(page*size,(page+1)*size).map(r=>'<tr><td colspan="'+span+'">'+rooms.format(r)[0]+'</td></tr>').join('')||
          '<tr><td colspan="'+span+'">没有匹配的结构。</td></tr>';
        host.querySelector('.sp-scroll').scrollTop=0;
        return;
      }
      if(cave&&el('kind').value==='grotto'){
        table.querySelector('tbody').innerHTML=rows.slice(page*size,(page+1)*size).map(([k,state,pos,before,after])=>{
          const a=escape(cell(k,before)),b=escape(cell(k,after));
          return `<tr data-sc-kept="${state}" data-sc-state="${state?4:0}"><td>${kinds[k]}</td>
            <td>${pos%r.width},${Math.floor(pos/r.width)}</td><td>${a}</td>${direct?'':'<td>'+a+'</td>'}
            <td>${b}</td><td>${caveLabels[state]}</td></tr>`;
        }).join('')||`<tr><td colspan="${direct?5:6}" class="empty-state">没有符合条件的保留层</td></tr>`;
        host.querySelector('.sp-scroll').scrollTop=0;
        return;
      }
      host.querySelector('tbody').innerHTML=rows.slice(page*size,(page+1)*size).map(([k,s,i,z])=>{
        const [name,id,...values]=contents(k,i);
        if(direct)values.splice(1,1);
        const at=z===undefined?'':`<small>${zones[z]}</small>`;
        return `<tr data-sc-state="${s}"><td>${kinds[k]}${at}</td><td>${escape(name)}<small>${escape(id)}</small></td>
          ${values.map(v=>`<td>${escape(v)}</td>`).join('')}<td>${labels[s]}</td></tr>`;
      }).join('')||`<tr><td colspan="${direct?5:6}" class="empty-state">没有符合条件的变化</td></tr>`;
      host.querySelector('.sp-scroll').scrollTop=0;
    }
    function filter(){
      const f=el('kind').value,t=el('state').value;
      const q=el('find').value.toLowerCase().replaceAll('，',',').replace(/\s/g,'');
      const showRooms=f==='rooms'&&r.rooms?.ok;
      const local=f==='boundary'&&!!boundary;
      const grotto=f==='grotto'&&!!cave;
      table.classList.toggle('sp-boundary',local);
      el('state').hidden=direct||!!showRooms||local||grotto;
      el('state').disabled=!!showRooms||local||grotto;
      if(cave){el('cave').hidden=!grotto;el('cave').disabled=!grotto;}
      if(boundary){
        el('zone').hidden=!local;
        el('zone').disabled=!local;
        el('totals').innerHTML=local?zones.map((name,i)=>i===4&&!boundary.counts[i]?'':`<span>${name} <b>${boundary.counts[i]}</b></span>`).join(''):summaryHTML;
      }
      if(showRooms){
        rooms=window.CTWRoomDelta.present(r.rooms,el('find').value.trim().toLowerCase(),escape);
        rows=rooms.rows;page=0;
        head.innerHTML='<tr><th colspan="'+(direct?5:6)+'">结构复核 · 原档 → '+(working?'工作档':direct?'导出副本':'所选文件')+' · 展开查看图层和固定对象</th></tr>';
        el('hint').textContent=rooms.summary+' 同一变化可能出现在多个登记内，不重复计入方案统计。';
        paint();return;
      }
      if(rooms){rooms=null;head.innerHTML=originalHead;}
      if(grotto){
        el('totals').innerHTML=caveLabels.map((name,i)=>`<span>${name} <b>${cave.counts[i]}</b></span>`).join('');
        el('hint').textContent='洞穴 #'+(cave.registration+1)+' · 按原始材质逐层核对，包含主门外围一圈以外的保留层。变化已计入清单外，无法判断变化原因。';
        const sub=el('cave').value;
        rows=cave.rows.filter(([side,state,pos,before,after])=>{
          if(sub==='changed'?!state:sub!=='all'&&Number(sub)!==state)return false;
          const at=pos%r.width+','+Math.floor(pos/r.width);
          if(/^\d+,\d+$/.test(q))return q===at;
          return !q||[at,kinds[side],cell(side,before),cell(side,after),caveLabels[state]].some(v=>v.toLowerCase().includes(q));
        });
        page=0;paint();return;
      }
      el('hint').textContent=local?boundary.summary:hint;
      const coords=/^(-?\d+),(-?\d+)$/.exec(q);
      const part=local?el('zone').value:'';
      const add=(k,s,i,z)=>{
        if(local){
          if(part==='review'?s===0:part!=='all'&&Number(part)!==z)return;
        }else{
          if(f!=='all'&&Number(f)!==k)return;
          if(t==='target'?s===4:t==='needed'?s===0||s===4:t!=='all'&&Number(t)!==s)return;
        }
        if(coords){
          if(k===7){
            if(objects[i].col!==Number(coords[1])||objects[i].row!==Number(coords[2]))return;
          }else if(k>=4||r.layers[i][2]%r.width!==Number(coords[1])||
             Math.floor(r.layers[i][2]/r.width)!==Number(coords[2]))return;
        }else if((k===7||k===9)&&/^#\d+$/.test(q)){
          if(k===9){
            if('#'+people[i].serial!==q)return;
          }else{
            const o=objects[i],d=changes.get(objectKey(o));
            if(![o.original_serials,d?.before,d?.after].some(ids=>ids?.some(id=>'#'+id===q)))return;
          }
        }else if(q&&!contents(k,i).some(v=>v.toLowerCase().replace(/\s/g,'').includes(q)))return;
        rows.push([k,s,i,z]);
      };
      rows=[];page=0;
      if(local){
        boundary.rows.forEach(row=>add(...row));
        paint();return;
      }
      r.records.forEach((v,i)=>add(v.kind,v.status,i));
      r.layers.forEach(([k,s],i)=>add(k,s,i));
      r.quests.forEach((_,i)=>add(6,4,i));
      objects.forEach((v,i)=>add(7,i<targets.length?v.status:4,i));
      events.forEach((_,i)=>add(8,4,i));
      people.forEach((row,i)=>add(9,row.status,i));
      basics.forEach((row,i)=>add(10,row.status,i));
      paint();
    }
    el('kind').onchange=()=>{
      if(rooms||el('kind').value==='rooms'||boundary&&(!el('zone').hidden||el('kind').value==='boundary')||
        cave&&(!el('cave').hidden||el('kind').value==='grotto'))el('find').value='';
      const kind=el('kind').value;
      if(['6','8'].includes(kind)||kind==='7'&&!targets.length||kind==='9'&&!targetsPeople.length)el('state').value='4';
      if((kind==='9'&&targetsPeople.length&&!outsidePeople.length||kind==='7'&&targets.length&&!other.length)&&el('state').value==='4')el('state').value='target';
      filter();
    };
    if(boundary)el('zone').onchange=filter;
    if(cave)el('cave').onchange=filter;
    el('state').onchange=filter;
    el('find').oninput=filter;
    el('prev').onclick=()=>{if(page>0){page--;paint();}};
    el('next').onclick=()=>{if((page+1)*size<rows.length){page++;paint();}};
    el('back').onclick=back;
    if(need)el('state').value='needed';
    filter();
  }

  // An archive owns its own baseline. It carries no slot identity or restore
  // rights and is checked by the backend again on every comparison.
  function checkArchive(result){
    const hash=s=>typeof s==='string'&&/^[a-f0-9]{64}$/.test(s);
    const p=result?.project,plan=p?.plan;
    if(result?.ok!==true||result.retained!==true||result.read_only!==true||
       result.verified_rollback!==true||!hash(result.revision)||p?.format!=='ctw-save-project/1'||
       !/^game\d+\.sav$/i.test(p.file)||!hash(p.source_sha256)||!hash(p.copy_sha256)||
       p.source_sha256===p.copy_sha256||!Array.isArray(plan?.technology)||
       ![result.bytes,p.changed_bytes,p.total_technology,p.total_inventory,p.tiles,p.quests].every(ok)||
       result.bytes<8||result.bytes>64*1024*1024||!p.changed_bytes||p.changed_bytes>result.bytes||
       p.tiles<1||p.tiles>200000||plan.technology.length>p.total_technology||
       plan.technology.length>2048)return false;
    const counted=new Set();
    for(const e of plan.technology){
      if(typeof e?.id!=='string'||!e.id||counted.has(e.id.toLowerCase())||e.before===e.after||
         ![0,1,2].includes(e.after)||!Number.isFinite(e.progress)||
         !(e.before===0&&e.progress===0||e.before===1&&e.progress>=0&&e.progress<1||e.before===2&&e.progress===1))return false;
      counted.add(e.id.toLowerCase());
    }
    for(const [k,format,digest] of [['map','ctw-map-copy/1','candidate_sha256'],['inventory','ctw-inventory-copy/1','copy_sha256']]){
      const doc=plan[k];
      if(doc===null)continue;
      if(doc?.format!==format||doc.file!==p.file||doc.source_sha256!==p.source_sha256||!hash(doc[digest]))return false;
      if(k==='inventory'){
        if(!Array.isArray(doc.entries)||!doc.entries.length||doc.changed!==doc.entries.length||
           doc.changed>p.total_inventory||!doc.entries.every(e=>typeof e?.id==='string'&&e.id&&
             ok(e.before)&&ok(e.after)&&e.before!==e.after))return false;
      }else if(doc.blocked||!ok(doc.cells)||!doc.cells||doc.cells>p.tiles||
          !['front','inner','water','explored'].every(key=>ok(doc[key])&&doc[key]<=doc.cells))return false;
    }
    if(result.manifest!==undefined){
      const map=result.manifest==='map-project.json',stock=result.manifest==='inventory-project.json';
      const person=result.manifest==='resident-project.json',objects=result.manifest==='save-object-plan.json';
      // An independent export has exactly one native document. Equipment
      // balances belong to that resident, never to a second inventory edit.
      if(!(map||stock||person||objects)||plan.basics||p.added_room!==undefined||plan.technology.length||
         (map?plan.map?.candidate_sha256!==p.copy_sha256:plan.map!==null)||
         (stock?plan.inventory?.copy_sha256!==p.copy_sha256:plan.inventory!==null)||
         (person?plan.residents?.length!==1||plan.residents[0]?.copy_sha256!==p.copy_sha256:plan.residents!==undefined)||
         (objects?!plan.objects||!p.object_removal:plan.objects!==undefined))return false;
    }
    if(result.whole_slot!==undefined&&!window.CTWProjectSlot.valid(result.whole_slot,result))return false;
    return joint(p)&&!!(plan.basics?.length||plan.technology.length||plan.inventory||plan.map||plan.residents?.length||plan.objects);
  }
  function checkGateArchive(result){
    const hash=s=>typeof s==='string'&&/^[a-f0-9]{64}$/.test(s);
    const p=result?.project,plan=p?.plan,doc=plan?.gate,original=doc?.gate,after=doc?.after;
    if(result?.ok!==true||result.retained!==true||result.read_only!==true||result.verified_rollback!==true||
       result.manifest!=='gate-project.json'||p?.format!=='ctw-save-project/1'||!hash(result.revision)||
       !/^game\d+\.sav$/i.test(p.file)||!hash(p.source_sha256)||!hash(p.copy_sha256)||p.source_sha256===p.copy_sha256||
       plan.basics?.length||plan.technology?.length||plan.inventory||plan.map||plan.residents?.length||plan.objects||
       doc?.format!=='ctw-gate-copy/1'||doc.file!==p.file||doc.source_sha256!==p.source_sha256||
       !hash(doc.copy_sha256)||doc.copy_sha256!==p.copy_sha256||
       !original||original.serial<=0||!Array.isArray(original.parts)||original.parts.length!==5||
       original.parts.some((v,i)=>v.id!==original.id+'_block'+(i+1)||v.present!==false)||
       !after||after.serial!==original.serial||!Array.isArray(after.parts)||after.parts.length!==5||
       after.parts.some((v,i)=>v.id!==original.id+'_block'+(i+1)||v.present!==true))return false;
    return p.gate?.serial===after.serial&&Array.isArray(p.gate.parts)&&p.gate.parts.length===5&&
      p.gate.parts.every((v,i)=>v.id===original.id+'_block'+(i+1)&&v.present===true)&&
      p.changed_bytes===6&&doc.verified_rollback===true&&doc.game_verified===false&&
      doc.inventory_changed===false;
  }
  window.CTWRetainedProject=({dialog,invoke,escape,integer,isCurrent})=>{
    dialog('复核存档副本',`<section id="save-project">
      <div id="sp-editor" class="sp-archive">
        <div id="sp-default-view">
        <div class="sp-line ss-entry"><div class="help">选择保留原档的单项、整合或整槽副本，或保留两份来源的结构回退副本。复核无需原槽位。</div>
          <button class="btn soft" id="sp-sessions">打开副本槽…</button></div>
        <div id="sp-summary"></div>
        <div class="sp-line sp-head">
          <button class="btn soft" id="sp-choose">选择目录…</button>
          <button class="btn soft" id="sp-slot" hidden disabled>整槽演练…</button>
          <button class="btn soft" id="sp-rehearse" disabled title="在独立临时目录中应用这份世界副本，再还原所保留的原档。不会覆盖存档槽位。">演练单档回退</button>
          <button class="btn" id="sp-compare" disabled>对照后续存档…</button>
          <input type="file" id="sp-later-file" accept=".sav" hidden>
          <button class="btn primary" id="sp-inspect" disabled>查看方案变化</button>
        </div></div>
        <div id="sp-slot-view" hidden>
          <div class="sp-line"><strong id="sp-slot-head"></strong>
            <button id="sp-slot-trial" class="btn soft" title="另建完整备份和可撤销的工作档，原槽位不变" disabled>新建副本槽</button>
            <button id="sp-slot-back" class="btn">返回方案</button></div>
          <div id="sp-slot-options"><select id="sp-slot-select" aria-label="选择原档匹配的槽位"></select></div>
          <div class="sp-scroll"><table class="v2-table"><thead><tr>
            <th>文件</th><th>原始字节</th><th>原档摘要</th><th>方案摘要</th><th>处理</th>
          </tr></thead><tbody id="sp-slot-table"></tbody></table></div>
          <div class="sp-line" id="sp-slot-actions">
            <label class="sp-keep"><input type="checkbox" id="sp-slot-keep">保留两份槽位副本</label>
            <button class="btn primary" id="sp-slot-run" disabled>演练应用与回退</button>
          </div>
        </div>
        <div id="sp-status" role="status"></div>
      </div><div id="sp-later" hidden></div></section>`);
    const host=document.getElementById('save-project'),el=k=>host.querySelector('#sp-'+k);
    const editor=el('editor'),viewer=el('later');
    let preview=null,busy=false;
    const current=()=>host.isConnected&&isCurrent();
    const note=(msg,warn=false)=>{el('status').textContent=msg;el('status').classList.toggle('gold',warn);};
    function sessions(origin,whole){
      if(!current()||busy||editor.hidden)return;
      const pending=preview;
      editor.hidden=true;viewer.hidden=false;controls();
      const expected=whole?{slot:whole.slot,files:whole.files,file:pending.project.file,
        source_sha256:pending.project.source_sha256,copy_sha256:pending.project.copy_sha256}:undefined;
      window.CTWSlotSession({origin,expected,viewer,invoke,current:()=>current()&&preview===pending,back:()=>{
        viewer.hidden=true;viewer.replaceChildren();editor.hidden=false;controls();
        el(whole?'slot-trial':'sessions').focus();
      }});
    }
    el('sessions').onclick=()=>sessions();
    const slot=window.CTWProjectSlot.mount({el,get:()=>preview,invoke,escape,integer,note,current,sessions,
      working:()=>busy||editor.hidden,lock:v=>{busy=v;controls();}});
    function controls(){
      const blocked=busy||!current()||editor.hidden||!el('slot-view').hidden;
      el('sessions').disabled=el('choose').disabled=blocked;
      el('slot').hidden=!preview;
      el('slot').disabled=blocked||!preview;
      el('rehearse').disabled=el('inspect').disabled=el('compare').disabled=el('later-file').disabled=blocked||!preview;
    }
    function forget(){
      preview=null;
      slot.reset();
      el('summary').replaceChildren();
    }
    el('choose').onclick=async()=>{
      if(!current()||busy||editor.hidden)return;
      busy=true;forget();controls();note('等待选择目录并重算方案…');
      try{
        const result=await invoke('open_retained_project');
        if(!current())return;
        if(result?.cancelled===true){note('已取消选择。');return;}
        if(window.CTWSnapshotReview?.validArchive(result)){
          return window.CTWSnapshotReview({dialog,invoke,escape,integer,isCurrent,label:result.slot,
            args:{slot:result.slot,profile:null,snapshot_id:result.snapshot_id},archive:result});
        }
        const gateArchive=result?.manifest==='gate-project.json';
        if(gateArchive&&!checkGateArchive(result))throw Error(result?.error||'传送门副本不完整或来源不一致，请重新选择目录。');
        if(!gateArchive&&!checkArchive(result))throw Error(result?.error||'原档、清单或副本不一致，请重新选择目录。');
        const p=result.project,plan=p.plan,a=p.added_room;
        if(gateArchive){
          const g=plan.gate.gate;
          el('summary').innerHTML='<strong>'+escape(p.file+' · 传送门部件副本 · '+g.id+' #'+g.serial+' · '+g.col+','+g.row)+'</strong>'+
            '<div class="sp-digest"><span>原档</span><code>'+p.source_sha256+'</code></div>'+
            '<div class="sp-digest"><span>副本</span><code>'+p.copy_sha256+'</code></div>';
          note('已打开传送门部件副本。可查看五个部件、演练临时回退。未验证游戏加载或实际激活。');
          preview=result;slot.renderHeader(result);el('rehearse').textContent='演练传送门副本回退';
          el('rehearse').title='在临时目录应用五个部件标记，再逐字节还原原档。';
          return;
        }
        const details=a?[a.label]:result.manifest?[]:['科技 '+plan.technology.length+' 项'];
        if(result.whole_slot)details.unshift(result.whole_slot.slot+' 整槽 '+result.whole_slot.files.length+' 份文件');
        if(plan.inventory||p.resident_stock?.length||!a&&!result.manifest)details.push('库存 '+((plan.inventory?.changed||0)+(p.resident_stock?.length||0))+' 项');
        if(plan.map||!a&&!result.manifest)details.push('地图 '+(plan.map?.cells||0)+' 格');
        if(plan.basics?.length)details.push('基础 '+plan.basics.length+' 项');
        if(plan.residents?.length)details.push('居民 '+plan.residents.length+' 人');
        if(p.object_removal)details.push('手选对象 '+p.object_removal.removed+' 条');
        if(plan.map?.picked_room?.intersection)details.push('保留洞穴 '+plan.map.picked_room.intersection.retained+' 层');
        const hashes=[['原档',p.source_sha256],['副本',p.copy_sha256]];
        if(a)hashes.unshift(['较早',a.earlier_sha256]);
        el('summary').innerHTML='<strong>'+escape([p.file,...details].join(' · '))+'</strong>'+
          hashes.map(([label,hash])=>'<div class="sp-digest"><span>'+label+'</span><code>'+hash+'</code></div>').join('');
        if(a){
          const action=a.mode==='objects'?'仅取出手选对象 '+p.object_removal.removed+' 条，全部图层保留':
            '仅回退新增前景 '+a.selection.front+' 层、内层 '+a.selection.inner+' 层'+(a.mode==='layers'?'，全部对象保留':'');
          note('已核对两份来源。'+action+'。未确认归属和游戏载入。');
        }
        else note('清单与重算结果一致。共变化 '+p.changed_bytes+' 字节，保留 '+p.quests+' 条任务。未验证游戏载入。');
        preview=result;
        slot.renderHeader(result);
        el('rehearse').textContent=result.whole_slot?'演练整槽回退':'演练单档回退';
        el('rehearse').title=result.whole_slot?'在独立临时目录中应用整槽副本并还原全部原档文件。':'在独立临时目录中应用世界副本并还原原档。';
      }catch(e){if(current())note(String(e?.message||e),true);}
      finally{busy=false;if(host.isConnected)controls();}
    };
    async function inspect(file){
      if(!current()||!preview||busy||editor.hidden)return;
      const pending=preview,p=pending.project;
      const valid=()=>current()&&pending===preview;
      const source={retained:true,sha256:p.source_sha256};
      busy=true;controls();note('正在重新核对原档、清单和副本…');
      try{
        const gate= pending.manifest==='gate-project.json';
        const report=gate?await invoke('review_retained_gate',{revision:pending.revision}):
          file?await load(file,source,pending,invoke,valid):
          await invoke('review_retained_changes',{revision:pending.revision});
        if(!valid())return;
        if(gate){
          if(!report?.ok||report.revision!==pending.revision||report.original_sha256!==p.source_sha256||
             report.copy_sha256!==p.copy_sha256||report.before?.parts?.length!==5||
             report.after?.parts?.length!==5||!report.after.parts.every(v=>v.present===true))
            throw Error(report?.error||'传送门部件复核结果与清单不一致。');
          viewer.innerHTML='<div class="sp-line sp-head"><strong>传送门部件复核 · '+escape(p.file)+'</strong>'+
            '<button class="btn" id="sc-back-gate">返回副本</button></div>'+
            '<p class="help">原档与副本均按同一记录序号核对。只展示部件和组合标记，未知字段保持原值。</p>'+
            '<table class="v2-table"><thead><tr><th>部件</th><th>原档</th><th>副本</th></tr></thead><tbody>'+
            report.after.parts.map((v,i)=>'<tr><td>'+escape(v.id)+'</td><td>'+String(report.before.parts[i].present?'已装':'未装')+'</td><td>'+String(v.present?'已装':'未装')+'</td></tr>').join('')+
            '</tbody></table><p class="help">副本回退演练只在临时目录中进行，原存档保持不变。</p>';
          el('sc-back-gate').onclick=()=>{viewer.hidden=true;viewer.replaceChildren();editor.hidden=false;controls();el('inspect').focus();};
          editor.hidden=true;viewer.hidden=false;note('传送门五个部件已复核。未验证游戏加载或实际激活。');return;
        }
        if(!file&&(!validate(report,source,pending,p.copy_sha256)||report.roster!==undefined||report.quests.length||report.fields?.changes?.length||
              report.residents?.some(row=>row.status!==0)||report.basics?.some(row=>row.status!==0)||!objectsMatch(report,p,true)||report.counts.some(row=>sum(row.slice(1)))))throw Error(report?.error||'方案与导出文件不一致，请重新选择目录。');
        show(viewer,file||{name:p.file},report,escape,()=>{
          viewer.hidden=true;viewer.replaceChildren();editor.hidden=false;
          controls();el(file?'compare':'inspect').focus();
        },!file);
        editor.hidden=true;viewer.hidden=false;
        note(file?'已对照 '+file.name+'。请自行确认文件来源。':'已逐项核对导出副本，全部目标与方案一致。');
      }catch(e){
        if(valid()){
          if(!file)forget();
          note(String(e?.message||e),true);
        }
      }finally{busy=false;if(host.isConnected)controls();}
    }
    el('inspect').onclick=()=>inspect(null);
    el('rehearse').onclick=async()=>{
      if(!current()||!preview||busy||editor.hidden)return;
      const pending=preview,p=pending.project;
      busy=true;controls();note('正在临时目录中应用副本并还原原档…');
      try{
        const r=await invoke('rehearse_retained_project',{revision:pending.revision});
        if(!current()||preview!==pending)return;
        const bytes=pending.bytes+(p.length_delta??0);
        if(r?.ok!==true||r.read_only!==true||r.rehearsal_only!==true||r.loaded_in_game!==false||
           r.file!==p.file||r.revision!==pending.revision||r.applied?.sha256!==p.copy_sha256||
           !ok(bytes)||bytes<8||r.applied.size!==bytes||r.returned?.sha256!==p.source_sha256||
           r.returned.size!==pending.bytes)throw Error(r?.error||'演练结果与复核目录不一致，请重新选择。');
        if(pending.whole_slot){
          if(!window.CTWProjectSlot.checked(r,pending.whole_slot,pending))throw Error('整槽结果与保存的目录不一致，请重新选择。');
          note('已在临时目录应用 '+p.file+' 副本并还原整槽，'+r.whole_slot.files.length+' 份文件均逐字节一致。未写入槽位，未验证游戏载入。');
        }else{
          if(r.whole_slot!==undefined)throw Error('演练范围不一致，请重新选择。');
          note('已在临时目录应用 '+p.file+' 副本并还原原档，两次结果均与预期逐字节一致。未写入槽位，未验证游戏载入。');
        }
      }catch(e){
        if(current()&&pending===preview){forget();note(String(e?.message||e),true);}
      }finally{busy=false;if(host.isConnected)controls();}
    };
    el('compare').onclick=()=>el('later-file').click();
    el('later-file').onchange=()=>{
      const f=el('later-file').files?.[0];el('later-file').value='';
      if(f)inspect(f);
    };
    controls();
  };
  function session(host,p,data,back,file){
    const {preview,report:r}=data,project=preview?.project,applied=p.step>0;
    const ok=applied?0:1;
    if(data.ok!==true||data.isolated!==true||data.read_only!==true||data.id!==p.id||
       data.stamp!==p.stamp||data.step!==p.step||!preview?.ok||preview.read_only!==true||
       !preview.verified_rollback||!/^[a-f0-9]{64}$/.test(preview.revision)||project?.format!=='ctw-save-project/1'||
       project.file!==p.file||project.source_sha256!==p.source_sha256||
       project.copy_sha256!==(applied?p.sha256:p.copy_sha256)||
       !validate(r,{sha256:p.source_sha256},preview,file?file.sha256:p.sha256)||
       !file&&(r.quests.length||r.fields?.changes?.length||
       (applied&&!objectsMatch(r,project,true))||r.roster?.changes?.length||r.residents?.some(row=>row.status!==ok)||r.basics?.some(row=>row.status!==ok)||
       r.object_targets?.some(row=>row.status!==ok)||r.counts.some(row=>row.some((n,i)=>i!==ok&&n))))
      throw Error('副本槽的逐项核对结果与选定步骤不一致，请重新打开。');
    const escape=value=>{const node=document.createElement('div');node.textContent=value;return node.innerHTML.replaceAll('"','&quot;').replaceAll("'","&#39;");};
    const name=file?(applied?'已应用至第 '+p.step+' 步':'全部待应用项')+' · '+file.name:p.file+' · 第 '+p.step+' 步';
    show(host,{name},r,escape,back,!file&&applied,file?'external':'working');
  }
  window.CTWSaveComparison={load,show,residents,objectPlan,pairedRoom,joint,session,attachment};
})();
