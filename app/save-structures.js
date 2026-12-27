// Review only the selected disk file. A new map draft starts with explicit
// layer selection and an independent check of the Rust preview.
(() => {
  'use strict';
  const int=Number.isSafeInteger, abs=(n,max)=>int(n)&&n>=0&&n<max;
  const on=(o,b)=>o.on_map&&!o.moving&&o.col>=b.col&&o.row>=b.row&&o.col<b.col+b.width&&o.row<b.row+b.height;
  const state={registered:'仅登记',matched:'逐层吻合',candidate:'候选'};
  const sideKey=(d,width)=>(d.row*width+d.col)*2+Number(d.layer==='inner');
  const movingId=id=>['dwarf_ghost','goblin_airship','alien_spaceshuttle'].includes(id);
  const coord=o=>'('+o.col+', '+o.row+')';
  const variant=t=>t.file+(t.variant?' · 组合 '+t.variant:'');
  // Disk records are compared at one position at a time. Moving a record
  // produces two rows and does not link identities across files.
  function validDelta(d,width,height){
    if(!d?.ok)return d?.ok===false&&typeof d.error==='string';
    if(![d.added,d.removed,d.renumbered,d.before_count,d.after_count,d.before_rooms,d.after_rooms].every(n=>int(n)&&n>=0)||
       typeof d.rooms_changed!=='boolean'||d.before_count>20000||d.after_count>20000||
       !Array.isArray(d.rows)||d.rows.length>d.before_count+d.after_count||
       d.before_count+d.added!==d.after_count+d.removed)return false;
    let added=0,removed=0,renumbered=0,markers=0;
    const keys=new Set(),seen=[new Set(),new Set()];
    for(const o of d.rows){
      if(!o||typeof o.id!=='string'||!o.id||typeof o.name!=='string'||!int(o.col)||!int(o.row)||
         o.on_map!==(abs(o.col,width)&&abs(o.row,height))||o.moving!==movingId(o.id))return false;
      const key=o.id+coord(o);
      if(keys.has(key))return false;
      keys.add(key);
      for(const [side,codes] of [o.before,o.after].entries()){
        if(!Array.isArray(codes))return false;
        let last=0;
        for(const n of codes){
          if(!int(n)||n<=last||n>=4294967295||seen[side].has(n))return false;
          last=n;seen[side].add(n);
        }
      }
      const a=o.before.length,b=o.after.length;
      const changed=o.changed_markers??[],before=new Set(o.before),after=new Set(o.after);
      if(!Array.isArray(changed)||changed.length>Math.min(a,b)||
         !changed.every((n,i)=>before.has(n)&&after.has(n)&&(!i||changed[i-1]<n)))return false;
      const same=a===b&&o.before.every((n,i)=>n===o.after[i]);
      if(same&&!changed.length)return false;
      markers+=changed.length;
      added+=Math.max(0,b-a);removed+=Math.max(0,a-b);renumbered+=Number(a===b&&!same);
    }
    return added===d.added&&removed===d.removed&&renumbered===d.renumbered&&markers===(d.marker_changes??0)&&
      seen[0].size<=d.before_count&&seen[1].size<=d.after_count;
  }
  const codes=a=>a.length?a.length+' 个 · '+a.map(n=>'#'+n).join('、'):'无';
  const markerText={same:'原位标记一致',renumbered:'同标记换号',changed:'原位标记变化',
    elsewhere:'另侧标记在其他类型或位置',unseen:'另侧未见此标记',ambiguous:'标记重复',unknown:'标记无法核对'};
  function markerFits(kind,id,others){
    if(!Object.hasOwn(markerText,kind)||!Array.isArray(others))return false;
    if(kind==='same')return others.includes(id);
    if(kind==='renumbered')return others.some(n=>n!==id);
    if(kind==='changed')return others.length>0;
    if(kind==='unseen')return others.length===0;
    return true;
  }
  const markerNote=o=>o.changed_markers?.length?'同号标记变化 '+o.changed_markers.map(n=>'#'+n).join('、'):'';
  window.CTWObjectDelta=Object.freeze({valid:validDelta,codes,coord,markerFits,markerNote,markerText:Object.freeze(markerText)});
  function verify(r,args,map){
    if(!r?.ok)throw Error(r?.error||'无法读取结构和对象');
    const p=r.report, rooms=p?.rooms,objects=p?.objects,backup=r.backup;
    const require=ok=>{if(!ok)throw Error('存档结构、图层或对象记录不一致，请重新读取地图。');};
    require(r.read_only===true&&r.live===false&&r.can_delete===false&&r.same_world_confirmed===false&&
      Object.entries(args).every(([k,v])=>r[k]===v)&&map.width===r.width&&map.height===r.height&&
      Array.isArray(rooms)&&rooms.length<=512&&Array.isArray(objects)&&objects.length<=20000&&backup);
    const position=o=>o&&typeof o.id==='string'&&typeof o.name==='string'&&int(o.col)&&int(o.row)&&
      o.on_map===(abs(o.col,map.width)&&abs(o.row,map.height));
    const serials=new Set(),coinciding=new Map(),allCells=new Map();
    for(const o of objects){
      require(position(o)&&o.moving===movingId(o.id)&&int(o.serial)&&o.serial>0&&o.serial<4294967295&&!serials.has(o.serial)&&Array.isArray(o.rooms)&&Array.isArray(o.matched));
      serials.add(o.serial);
      for(const [set,key] of [[coinciding,o.id+coord(o)],[allCells,coord(o)]])set.set(key,(set.get(key)||0)+1);
    }
    const unique=(a,n)=>Array.isArray(a)&&new Set(a).size===a.length&&a.every(i=>abs(i,n));
    require(p.moving===objects.filter(o=>o.moving).length&&objects.every(o=>!o.moving||(o.on_map&&!o.rooms.length&&!o.matched.length)));
    require(p.duplicate_groups===[...coinciding.values()].filter(n=>n>1).length&&
      p.shared_cells===[...allCells.values()].filter(n=>n>1).length&&p.outside===objects.filter(o=>!o.on_map).length);
    objects.forEach((o,j)=>{
      require(unique(o.rooms,rooms.length)&&unique(o.matched,rooms.length)&&
        o.rooms.every(i=>rooms[i].members.includes(j))&&o.matched.every(i=>rooms[i].anchors.includes(j))&&
        o.same===coinciding.get(o.id+coord(o))&&o.at_cell===allCells.get(coord(o)));
    });
    const dictionary=new Map(map.materials.map(m=>[m.id,m.name])),compared=new Set();
    function checkCandidate(room,c){
      const b=room.bounds,o=c?.object_review;
      const inside=d=>int(d?.col)&&int(d?.row)&&d.col>=b.col&&d.col<b.col+b.width&&d.row>=b.row&&d.row<b.row+b.height;
      const named=v=>typeof v==='string'&&v.length>0;
      require(c?.record_index===room.index&&typeof c.file==='string'&&c.file.length>0&&
        ['col','row','width','height'].every(k=>c.bounds?.[k]===b[k])&&
        int(c.matched)&&int(c.total)&&c.total<=2*b.width*b.height&&c.matched>=50&&c.matched*100>=95*c.total&&
        Array.isArray(c.differences)&&c.differences.length<=8&&c.total-c.matched===c.differences.length&&
        (c.variant===null||abs(c.variant,65536))&&o&&Array.isArray(o.details)&&o.details.length<=32&&
        (!Object.hasOwn(o,'unresolved')||room.kind===1&&c.file.startsWith('stone_eater_room_')&&int(o.unresolved)&&
          o.unresolved>=1&&o.expected>0&&o.unresolved+o.expected<=4096)&&
        [o.matched,o.expected,o.missing,o.duplicates,o.duplicate_objects,o.elsewhere,o.other,o.locations].every(n=>abs(n,1000001))&&
        o.expected===o.matched+o.missing+o.duplicates&&o.duplicate_objects>=o.duplicates*2&&
        room.members.length===o.matched+o.duplicate_objects+o.elsewhere+o.other&&o.details.length===Math.min(o.locations,32));
      const found=new Set();
      for(const d of c.differences){
        require(inside(d)&&['inner','front'].includes(d.layer)&&(d.expected===null||named(d.expected)));
        const id=map.tiles[d.row*map.width+d.col][Number(d.layer==='inner')],k=sideKey(d,map.width);
        require(!found.has(k)&&d.actual_id===(id===65535?null:id)&&d.actual===(id===65535?null:dictionary.get(id)));
        found.add(k);compared.add(k);
        if(backup.ok){
          const sample=backup.candidate_layers?.[k];
          require(sample===null||named(sample));
        }
      }
      require(!!window.CTWCandidateLayers.verify(c,map));
      const seen=new Set();
      for(const d of o.details){
        require(inside(d)&&named(d.id)&&typeof d.name==='string'&&['missing','matched','duplicate','other','elsewhere'].includes(d.state));
        const count=room.members.filter(j=>objects[j].id===d.id&&objects[j].col===d.col&&objects[j].row===d.row).length;
        const k=d.id+coord(d);
        require(!seen.has(k)&&count===d.count&&(d.state==='missing'?count===0:d.state==='matched'?count===1:d.state==='duplicate'?count>1:count>0));
        seen.add(k);
      }
    }
    let layerCount=0,areaBudget=0;
    rooms.forEach((room,i)=>{
      const {bounds:b,anchors,members,state:s,template:t}=room;
      require(room.index===i&&Object.hasOwn(state,s)&&b&&abs(b.col,map.width)&&abs(b.row,map.height)&&
        int(b.width)&&int(b.height)&&b.width>0&&b.height>0&&b.col+b.width<=map.width&&b.row+b.height<=map.height&&
        (areaBudget+=b.width*b.height)<=1000000&&unique(members,objects.length)&&unique(anchors,objects.length)&&
        members.every(j=>on(objects[j],b)&&objects[j].rooms.includes(i))&&
        anchors.every(j=>members.includes(j)&&objects[j].matched.includes(i)&&objects[j].same===1)&&Array.isArray(room.candidates));
      if(s!=='matched'){
        require(!t&&!anchors.length&&!room.template_key&&(s==='candidate'||!room.candidates.length));
        room.candidates.forEach(c=>checkCandidate(room,c));
        return;
      }
      require(/^[0-9a-f]{64}$/.test(room.template_key)&&anchors.length&&t&&typeof t.file==='string'&&Array.isArray(t.layers)&&t.layers.length===b.height&&
        Object.keys(b).every(key=>b[key]===t.bounds?.[key]));
      const counts=[0,0,0,0];
      let extra=0;
      t.layers.forEach((line,y)=>{
        require(typeof line==='string'&&line.length===b.width&&/^[0-3]+$/.test(line));
        for(let x=0;x<b.width;x++){
          const bits=Number(line[x]), pair=map.tiles[(b.row+y)*map.width+b.col+x];
          counts[bits]++;
          for(let side=0;side<2;side++){
            if(bits&(1<<side)){require(pair[side]!==65535);layerCount++;}
            else if(pair[side]!==65535)extra++;
          }
        }
      });
      require(t.front_only===counts[1]&&t.inner_only===counts[2]&&t.both===counts[3]&&t.other_layers===extra);
    });
    require(p.layers===layerCount&&p.matches===rooms.filter(v=>v.state==='matched').length&&p.near===rooms.filter(v=>v.state==='candidate').length);
    require(validDelta(backup,map.width,map.height));
    if(backup.ok)require(backup.candidate_layers&&typeof backup.candidate_layers==='object'&&
      !Array.isArray(backup.candidate_layers)&&Object.keys(backup.candidate_layers).length===compared.size);
    if(backup.ok)require(backup.after_count===objects.length&&backup.after_rooms===rooms.length&&/^[0-9a-f]{64}$/.test(backup.sha256));
    return p;
  }
  async function earlierFile(file,map){
    if(!/\.sav(?:\.bak)?$/i.test(file.name)||file.size<8||file.size>64*1024*1024)
      throw Error('请选择不超过 64 MB 的 .sav 或 .sav.bak 文件。');
    if(!int(file.lastModified)||file.lastModified<=0||file.lastModified>=map.modified_ms)
      throw Error('无法确认先后，请选择文件时间早于当前存档的文件。');
    if(!globalThis.crypto?.subtle)throw Error('当前环境无法计算文件摘要。');
    const bytes=new Uint8Array(await file.arrayBuffer());
    if(bytes.length!==file.size)throw Error('存档读取不完整。');
    const raw=await crypto.subtle.digest('SHA-256',bytes);
    const sha256=Array.from(new Uint8Array(raw),v=>v.toString(16).padStart(2,'0')).join('');
    if(sha256===map.sha256)throw Error('两份存档内容相同。');
    return [{backup:false,sha256,size:file.size,modified_ms:file.lastModified},bytes];
  }
  function packet(source,room,earlier,bytes,copy=null){
    const pair={source,template_key:room.template_key,earlier};
    const header=new TextEncoder().encode(JSON.stringify(copy?{pair,...copy}:pair));
    if(header.length>32768)throw Error('对照清单过大。');
    const data=new Uint8Array(4+header.length+bytes.length);
    new DataView(data.buffer).setUint32(0,header.length,true);
    data.set(header,4);data.set(bytes,4+header.length);
    return data;
  }
  const exactObject=(a,b)=>!!a&&!!b&&['id','col','row','on_map','serial'].every(key=>a[key]===b[key]);
  function checkSplit(r,objects,indices,size){
    const chosen=new Set(indices.map(i=>objects[i].serial)),cells=new Set(indices.map(i=>coord(objects[i])));
    const shared=objects.flatMap((o,i)=>!chosen.has(o.serial)&&cells.has(coord(o))?[i]:[]);
    const fits=(rows,picked)=>Array.isArray(rows)&&rows.length===picked.length&&
      rows.every((o,k)=>exactObject(o,objects[picked[k]]));
    if(!r||!fits(r.selected,indices)||!fits(r.same_cell_kept,shared)||
       r.original!==objects.length||r.kept!==objects.length-indices.length||
       ![r.original_bytes,r.selected_bytes,r.kept_bytes,r.verified_links,r.selected_behaviours].every(n=>int(n)&&n>=0)||
       r.selected_bytes+r.kept_bytes!==r.original_bytes||r.original_bytes>size||r.kept_bytes<4||
       r.selected_bytes<indices.length*96||r.verified_links<objects.length*2+r.selected_behaviours||
       r.selected_behaviours>indices.length*128||r.verified_links>objects.length*130||
       !/^[a-f0-9]{64}$/.test(r.table_sha256)||r.restored_sha256!==r.table_sha256)
      throw Error('记录、序号或还原结果不一致，请重新读取存档。');
    return shared;
  }
  // Recount both sides from the displayed source map. A correct total
  // alone cannot distinguish a hole from the other layer of a shared cell.
  function checkOutline(r,room,map,p){
    const t=room.template,b=room.bounds;
    const expected={cells:t.front_only+t.inner_only+t.both,front:t.front_only+t.both,inner:t.inner_only+t.both,
      preserved_layers:t.other_layers,opposite_layers:0,hole_layers:0,preserved_cells:0,protected_front:0,
      overlapping_anchors:room.anchors.filter(i=>p.objects[i].rooms.length>1).length,
      off_grid:p.outside,moving:p.moving,preserved_in_room:room.members.length-room.anchors.length,
      unchanged_outside:map.width*map.height-b.width*b.height,environment_cells:map.width*map.height,
      separate_tables:true,restored:true};
    const shared=[];
    for(let y=0;y<b.height;y++)for(let x=0;x<b.width;x++){
      const bits=Number(t.layers[y][x]),pair=map.tiles[(y+b.row)*map.width+b.col+x];
      if((bits===1||bits===2)&&pair[0]!==65535&&pair[1]!==65535){
        if(bits===2)expected.protected_front++;
        shared.push({col:b.col+x,row:b.row+y,front:pair[0],inner:pair[1],keep_front:bits===2});
      }
      const keep=Number(!(bits&1)&&pair[0]!==65535)+Number(!(bits&2)&&pair[1]!==65535);
      if(keep)expected.preserved_cells++;
      if(bits)expected.opposite_layers+=keep;
      else expected.hole_layers+=keep;
    }
    if(!r||Object.entries(expected).some(([k,v])=>r[k]!==v)||
       !Array.isArray(r.shared)||r.shared.length!==shared.length||shared.length!==r.opposite_layers||
       shared.some((cell,i)=>Object.entries(cell).some(([k,v])=>r.shared[i]?.[k]!==v)))
      throw Error('演练的图层、留白或对象与所选房间不一致，请重新读取存档。');
  }
  function outlineProof(r,material,escape,diffLink){
    const shared=r.shared.length?'<details class="sr-more" data-sr-shared><summary>同格保留明细 · 前景 '+r.protected_front+
      ' · 内层 '+(r.shared.length-r.protected_front)+'</summary>'+r.shared.map(d=>{
        const front='前景 '+escape(material(d.front)),inner='内层 '+escape(material(d.inner));
        return diffLink(d,d.keep_front?'保留前景':'保留内层',(d.keep_front?front:inner)+
          ' · 演练取出'+(d.keep_front?inner:front),'shared');
      }).join('')+'</details>':'';
    const outside=r.off_grid?' · 图外 '+r.off_grid:'';
    const moving=r.moving?' · 移动对象 '+r.moving:'';
    return '<section data-sr-layers><p>模板轮廓 <b>'+r.cells+' 格</b> · 前景 '+r.front+' 层 · 内层 '+r.inner+' 层</p>'+
      '<p>保留 '+r.preserved_layers+' 层 · 同格另一层 '+r.opposite_layers+' · 模板留白 '+r.hole_layers+
      ' · 登记内其他固定对象 '+r.preserved_in_room+'</p>'+
      (r.overlapping_anchors?'<p class="gold">'+r.overlapping_anchors+' 个锚点落在多个登记内，无法确认归属。</p>':'')+
      '<details class="sr-more"><summary>核对周边与回退</summary><p>登记外 '+r.unchanged_outside.toLocaleString()+
      ' 格未变化 · 水位与探索 '+r.environment_cells.toLocaleString()+' 格未变化'+outside+moving+
      '。图层副本已回退，独立对象表已合回。未生成可加载的存档。</p></details>'+shared+'</section>';
  }
  // Cross-check file-local serials separately from the serial-free baseline.
  function verifyRecords(report,room,map,objects){
    const c=report.changes,records=report.records;
    const require=ok=>{if(!ok)throw Error('对象序号、同格记录或存档对照不一致，请重新读取。');};
    require(c&&typeof report.comparable==='boolean'&&records?.executed===false&&records.ownership_confirmed===false&&
      Array.isArray(records.rows)&&records.rows.length===room.anchors.length&&
      [c.added_objects,c.duplicate_objects,c.matched_objects,c.shared_objects,c.neighbours?.missing,
       c.neighbours?.unexpected,c.distant_objects?.missing].every(Array.isArray));
    const serial=n=>int(n)&&n>0&&n<4294967295;
    const key=o=>JSON.stringify([o.id,o.col,o.row]);
    const groups=[c.added_objects,c.matched_objects,c.duplicate_objects].map(a=>new Set(a.map(key)));
    const occupied=new Set(c.shared_objects.map(key));
    const count=(m,k,n=1)=>m.set(k,(m.get(k)||0)+n);
    const current=new Map(),past=new Map(),lost=new Map(),priorSerials=new Map(),selected=[];
    for(const o of objects)if(!o.moving)count(current,coord(o));
    for(const [k,n] of current)past.set(k,n);
    for(const o of c.added_objects)count(past,coord(o),-1);
    for(const o of c.neighbours.missing)count(past,coord(o));
    for(const o of c.neighbours.unexpected)count(past,coord(o),-1);
    for(const o of [...c.neighbours.missing,...c.distant_objects.missing])count(lost,o.id);
    for(const [i,index] of room.anchors.entries()){
      const t=records.rows[i],o=objects[index],prev=t?.previous,used=t?.previous_use,cell=coord(o);
      require(exactObject(t?.current,o)&&markerFits(t.marker,o.serial,prev)&&Array.isArray(prev)&&prev.length<=20000&&
        prev.every((id,j)=>serial(id)&&(!j||id>prev[j-1]))&&groups[Math.min(2,prev.length)].delete(key(o)));
      for(const id of prev){
        require(!priorSerials.has(id));
        priorSerials.set(id,key(o));
      }
      require(t.other_after===current.get(cell)-1&&t.other_before===past.get(cell)-prev.length&&
        t.missing_elsewhere===(lost.get(o.id)||0)-Math.max(0,prev.length-1)&&
        [t.other_after,t.other_before,t.missing_elsewhere].every(n=>abs(n,20001)));
      if(used!==null)require(used&&used.serial===o.serial&&!prev.includes(o.serial)&&
        used.on_map===true&&abs(used.col,map.width)&&abs(used.row,map.height)&&
        typeof used.id==='string'&&used.id&&used.id.length<=128&&key(used)!==key(o));
      if(prev.length)continue;
      const shared=t.other_before+t.other_after>0;
      require(occupied.delete(key(o))===shared);
      if(report.comparable&&!shared&&!used&&t.marker==='unseen'&&!t.missing_elsewhere&&o.rooms.length===1)selected.push(index);
    }
    for(const {current:o,previous:prev,previous_use:used} of records.rows){
      if(priorSerials.has(o.serial)&&!prev.includes(o.serial))require(used&&key(used)===priorSerials.get(o.serial));
    }
    require(!occupied.size&&groups.every(g=>!g.size));
    if(selected.length&&selected.length<=512)checkSplit(records.split,objects,selected,map.size);
    else require(records.split===null);
  }
  // Recalculate the editable subset from the visible layer diagram. Keep
  // this separate from the Rust decoder and never send this mask to it.
  function copyMask(room,report,width,scope,selected=new Set(),peer=undefined){
    const b=room.bounds,t=room.template;
    const blocked=new Set(),fixed=new Set(),marks=new Set();
    const counts={front:0,inner:0,overlap:0,occupied:0,unselected:0};
    const area={left:b.col,top:b.row,right:b.col+b.width-1,bottom:b.row+b.height-1};
    for(const r of report.rooms){
      if(r===room||r.index===peer)continue;
      const a=r.bounds;
      for(let y=Math.max(b.row,a.row);y<=Math.min(area.bottom,a.row+a.height-1);y++)
        for(let x=Math.max(b.col,a.col);x<=Math.min(area.right,a.col+a.width-1);x++)blocked.add(y*width+x);
    }
    for(const o of report.objects)if(on(o,b)&&!selected.has(o.serial))fixed.add(o.row*width+o.col);
    for(let y=0;y<b.height;y++)for(let x=0;x<b.width;x++){
      const bits=Number(t.layers[y][x]),pos=(b.row+y)*width+b.col+x;
      for(let side=0;side<2;side++){
        if(!(bits&(1<<side)))continue;
        const layer=side?'inner':'front';
        if(scope!=='both'&&layer!==scope)counts.unselected++;
        else if(blocked.has(pos))counts.overlap++;
        else if(fixed.has(pos))counts.occupied++;
        else {counts[layer]++;marks.add(pos*2+side);}
      }
    }
    const label=t.file+(Number.isSafeInteger(t.variant)?' · 组合 '+t.variant:'');
    return {area,counts,marks,blocked,fixed,label,scope,registration:room.index,anchors_kept:room.anchors.length-selected.size,template_key:room.template_key};
  }
  // Classify every half-cell independently from the file comparison. A
  // retained side cannot appear as empty just because its neighbour changed.
  function coverageView(data,room,map,objects,{mask,picked},fail){
    const {area,marks,blocked,fixed,scope}=mask,b=room.bounds;
    const local=objects.filter(o=>on(o,b)),retained=local.filter(o=>!picked.has(o.serial));
    if(!Array.isArray(data?.masks)||data.masks.length!==b.height||
      !Array.isArray(data.retained_serials)||data.retained_serials.length!==retained.length||
      retained.some((o,i)=>o.serial!==data.retained_serials[i])||
      data.outside_cells!==map.tiles.length-b.width*b.height)fail();
    const drawing=[],counts={c:0,u:0,r:0,f:0,o:0};
    let opposite=0,other=0,rim=0,layers=0;
    for(let y=Math.max(0,b.row-1);y<=Math.min(map.height-1,area.bottom+1);y++){
      let line='',bits='';
      for(let x=Math.max(0,b.col-1);x<=Math.min(map.width-1,area.right+1);x++){
        const pos=y*map.width+x,pair=map.tiles[pos];
        if(y<b.row||y>area.bottom||x<b.col||x>area.right){
          rim++;layers+=Number(pair[0]!==65535)+Number(pair[1]!==65535);continue;
        }
        const t=+room.template.layers[y-b.row][x-b.col];
        const cleared=Number(marks.has(pos*2))+2*Number(marks.has(pos*2+1));
        bits+=cleared;
        pair.forEach((id,i)=>{
          const side=1<<i;
          const k=cleared&side?'c':id===65535?'.':!(t&side)?'o':
            scope!=='both'&&scope!==(i?'inner':'front')?'u':blocked.has(pos)?'r':fixed.has(pos)?'f':null;
          if(!k||k==='c'&&id===65535)fail();
          if(k!=='.')counts[k]++;
          if(k!=='.'&&k!=='c'){if(cleared)opposite++;else other++;}
          line+=k;
        });
      }
      if(bits){
        if(bits!==data.masks[drawing.length])fail();
        drawing.push(line);
      }
    }
    if(data.opposite!==opposite||data.other!==other||data.rim_cells!==rim||data.rim_layers!==layers||
      counts.c!==marks.size||counts.f!==mask.counts.occupied||counts.r!==mask.counts.overlap||counts.u!==mask.counts.unselected)fail();
    const view={
      names:{c:'清空',u:'未选层',r:'重叠保护',f:'对象保护',o:'非匹配层','.':'原为空'},
      colors:{c:'#efaa55',u:'#72b3db',r:'#b199df',f:'#62cca2',o:'#7a8793','.':'#19232d'},
      legend:Object.entries(counts).filter(([,n])=>n)
    };
    const entries=local.map(o=>({...o,name:(picked.has(o.serial)?'取出 ':'保留 ')+o.name+' #'+o.serial}));
    return {area,drawing,view,entries,
      title:`核对逐格结果 · 清空 ${counts.c} 层 · 保留 ${other+opposite} 层 / ${retained.length} 个固定对象`,
      note:`左半前景，右半内层，圆点为固定对象。保留同格另一层 ${opposite} 处。范围外 ${data.outside_cells} 格不变，含紧邻外圈 ${rim} 格、${layers} 层。`};
  }
  window.CTWSaveStructures=async(options,restore=null)=>{
    const {map,invoke,dialog,escape,isCurrent,locate,generations}=options;
    const {profile,slot,file,size,modified_ms,sha256}=map;
    const args={profile,slot,file,size,modified_ms,sha256};
    dialog('存档结构与对象',`<section id="save-structures">
      <div class="sr-title"><div id="sr-status" role="status">正在核对地图、房间登记与对象记录…</div>
        <div class="sr-compare"><button class="btn soft" id="sr-area" hidden title="框选后可复制或预览取出，只处理核对过的对象记录">框选对象</button>
        <button class="btn soft" id="sr-load-plan" hidden title="只恢复当前文件的勾选和复制落点">载入方案…</button>
        <input id="sr-plan-file" type="file" accept=".json,application/json" hidden>
        <button class="btn soft" id="sr-history" hidden title="逐层对照同名备份中的全部匹配房间和独立对象">房间变化</button>
        <button class="btn soft" id="sr-baseline" hidden title="保存此存档的全图双层材质和独立对象，可用于后续复查">保存全图基准</button></div></div>
      <div id="sr-main" hidden>
        <div class="sr-nav"><div class="segmented">
          <button data-sr-mode="rooms">房间</button><button data-sr-mode="objects">对象</button><button data-sr-mode="changes">备份差异</button>
        </div>
        <div class="sr-tools"><input type="search" id="sr-query" aria-label="搜索登记、模板、对象或坐标" placeholder="名称、ID、坐标或 #序号">
          <select id="sr-filter" aria-label="筛选列表"></select></div>
        <div id="sr-list"></div><div class="sr-title"><div id="sr-count" class="help"></div>
          <div id="sr-picks" hidden><button class="btn small ghost" id="sr-discard">清空勾选</button>
           <button class="btn small soft" id="sr-try" title="核对选中对象，验证整份副本能否还原。不会修改原档"></button></div></div></div>
        <div id="sr-detail"></div>
      </div>
      <div class="help" id="sr-foot" role="status">登记范围与模板吻合仅供定位。无法确认归属，不会移除方块或对象。</div>
    </section>`);
    const host=document.getElementById('save-structures');
    const active=()=>host.isConnected&&isCurrent();
    const el=id=>host.querySelector('#sr-'+id);
    const warn=msg=>{el('status').textContent=msg;el('status').classList.add('gold');el('main').hidden=true;};
    let data,p;
    try{
      data=await invoke('get_save_structure_review',args);
      if(!active())return;
      p=verify(data,args,map);
      if(options.survey&&!restore){
        const {source,backup:prior}=options.survey;
        const fits=(expected,current)=>Object.entries(expected).every(([k,v])=>current?.[k]===v);
        if(!fits(source,args)||!data.backup?.ok||!fits(prior,data.backup))throw Error('筛查后存档或备份已变化，请重新筛查。');
      }
    }catch(err){if(active())warn(String(err?.message||err));return;}
    const {objects,rooms}=p,backup=data.backup,changes=backup.ok?backup.rows:[];
    const foot=el('foot'),baseline=el('baseline');
    const canCapture=generations&&p.outside===0&&int(modified_ms)&&modified_ms>0;
    const unavailable=!backup.ok?backup.error:backup.outside?'备份含图外对象':
      backup.sha256===sha256?'两份存档完全相同':
      !int(backup.size)||backup.size<8||!int(backup.modified_ms)||backup.modified_ms<=0||backup.modified_ms>=modified_ms?
        '无法确认备份更早，可在“备份差异”中查看普通对照':'';
    let pending=false;
    const note=s=>{foot.textContent=s;foot.title=s;};
    baseline.hidden=!canCapture;
    baseline.onclick=async()=>{
      if(!active()||pending||!canCapture)return;
      baseline.disabled=pending=true;
      note('正在核对存档并保存全图基准…');
      try{
        const v=await invoke('export_save_world_baseline',{source:args});
        if(!active())return;
        const info=v?.info;
        if(!v?.ok||!v.path||v.live!==false||v.read_only!==true||v.can_delete!==false||
           v.source_sha256!==sha256||!generations.validInfo(info)||info.width!==map.width||
           info.height!==map.height||info.captured_ms!==modified_ms||v.moving!==p.moving||info.objects!==objects.length-p.moving||
           info.layers!==map.tiles.reduce((n,[a,b])=>n+Number(a!==65535)+Number(b!==65535),0))
          throw Error(v?.error||'导出的基准与当前存档不一致。');
        note('全图基准已回读核验 · '+(p.moving?'未计入 '+p.moving+' 个移动对象 · ':'')+v.path);
      }catch(e){if(active())note(String(e?.message||e));}
      finally{baseline.disabled=pending=false;}
    };
    const materials=new Map(map.materials.map(m=>[m.id,m.title]));
    const material=id=>id===65535?'空':materials.get(id)||'#'+id;
    const nav=[...host.querySelectorAll('[data-sr-mode]')];
    const list=el('list'),detail=el('detail'),query=el('query'),filter=el('filter');
    const label=(r)=>r.title||r.candidates[0]?.file||r.possible||(r.kind===1?'洞穴登记':'房间登记');
    const matches=(v,q)=>q.every(x=>x.startsWith('#')?v.split(/\s+/).includes(x):v.toLowerCase().includes(x));
    let mode='rooms';
    el('main').hidden=false;
    el('status').textContent=slot+' / '+file+'　·　'+map.width+' × '+map.height+'　·　逐层吻合 '+p.matches+'　·　候选 '+p.near+'　·　仅登记 '+(rooms.length-p.matches-p.near);
    el('status').title=sha256;
    nav.forEach((b,i)=>b.textContent+=' '+[rooms.length,objects.length,backup.ok?changes.length:'—'][i]);
    const picks=new Set((restore?.picks||[]).filter(n=>objects.some(o=>o.serial===n&&o.on_map&&!o.moving)));
    let rehearsal=null,proofNote='';
    const available=o=>o.on_map&&!o.moving;
    const marked=()=>objects.flatMap((o,i)=>picks.has(o.serial)?[i]:[]);
    // A plan refers to the fixed-record order of this exact disk image.
    // Never use an ordinal or an old file's serial to select a different save.
    const fixed=objects.filter(available);
    const loadPlan=el('load-plan'),planFile=el('plan-file');
    el('history').onclick=()=>{
      if(pending||rehearsal||!active()||!backup.ok)return;
      window.CTWRoomDelta.open({host,active,invoke,source:args,backup,map,report:p,escape,survey:options.survey,jump:index=>{
        switchMode('rooms');
        const entry=list.querySelector('[data-sr-room="'+index+'"]');
        entry?.click();entry?.scrollIntoView({block:'nearest'});
      }});
    };
    let planEpoch=0,copyInput=null;
    const planFormat='ctw-save-object-plan/1';
    const sameAnchor=(a,b)=>!!a&&!!b&&a.id===b.id&&a.col===b.col&&a.row===b.row;
    function checkPlan(v,selection,doc){
      const fail=()=>{throw Error('方案、勾选对象或复制落点不一致，保留当前选择。');};
      if(!v?.ok)throw Error(v?.error||'无法核对对象方案。');
      if(v.format!==planFormat||v.read_only!==true||v.live!==false||v.executed!==false||v.can_delete!==false||
         v.ownership_confirmed!==false||v.source_sha256!==sha256||!int(v.captured_ms)||v.captured_ms<=0||
         !/^[0-9a-f]{64}$/.test(v.sha256)||v.outside!==p.outside||v.moving!==p.moving||v.fixed!==fixed.length||
         !Array.isArray(v.serials)||!v.serials.length||v.serials.length>512||!Array.isArray(v.source)||
         v.source.length!==v.serials.length||!Array.isArray(v.targets)||!['remove','copy'].includes(v.action?.kind))fail();
      const copy=v.action.kind==='copy',s=new Set(v.serials);
      const ids=fixed.flatMap((o,i)=>s.has(o.serial)?[i]:[]);
      if(ids.length!==v.serials.length||v.targets.length!==(copy?ids.length:0)||
          ids.some((n,i)=>fixed[n].serial!==v.serials[i]||!sameAnchor(fixed[n],v.source[i])))fail();
      const {left,top}=v.action;
      if(copy){
        const x=Math.min(...v.source.map(o=>o.col)),y=Math.min(...v.source.map(o=>o.row));
        const filled=new Set(objects.map(coord));
        if(!abs(left,map.width)||!abs(top,map.height))fail();
        for(const [i,a] of v.source.entries()){
          const t=v.targets[i];
          if(!t||!abs(t.col,map.width)||!abs(t.row,map.height)||t.id!==a.id||t.col!==left+a.col-x||
             t.row!==top+a.row-y||filled.has(coord(t)))fail();
          filled.add(coord(t));
        }
      }
      if(selection){
        if(!v.path||typeof v.path!=='string'||v.captured_ms!==modified_ms||selection.serials.length!==ids.length||
           selection.serials.some((n,i)=>n!==v.serials[i])||copy!==(selection.kind==='copy')||
           (copy&&(left!==selection.left||top!==selection.top)))fail();
      }else{
        const z=doc?.projection;
        if(doc?.format!==planFormat||doc.read_only!==true||doc.executed!==false||doc.source_sha256!==sha256||
           doc.sha256!==v.sha256||doc.captured_ms!==v.captured_ms||doc.width!==map.width||doc.height!==map.height||
           doc.moving!==p.moving||doc.outside!==p.outside||!Array.isArray(doc.before)||doc.before.length!==fixed.length||
           doc.before.some((o,i)=>!sameAnchor(o,fixed[i]))||!Array.isArray(doc.selected)||doc.selected.length!==ids.length||
           doc.selected.some((n,i)=>n!==ids[i])||z?.action?.kind!==v.action.kind||
           (copy&&(z.action.left!==left||z.action.top!==top))||!Array.isArray(z.source)||z.source.length!==ids.length||
           z.source.some((o,i)=>!sameAnchor(o,v.source[i]))||!Array.isArray(z.copies)||z.copies.length!==v.targets.length||
           z.copies.some((o,i)=>!sameAnchor(o,v.targets[i])))fail();
      }
      return copy?{left:String(left),top:String(top)}:null;
    }
    loadPlan.onclick=()=>{if(active()&&mode==='objects'&&!loadPlan.disabled)planFile.click();};
    planFile.onchange=async()=>{
      const file=planFile.files?.[0];planFile.value='';
      if(!file||mode!=='objects'||!active()||loadPlan.disabled)return;
      if(!/\.json$/i.test(file.name)||!file.size||file.size>16*1024*1024){note('请选择 16 MB 以内的存档对象方案 JSON 文件。');return;}
      const token=++planEpoch,valid=()=>active()&&token===planEpoch&&mode==='objects';
      loadPlan.disabled=true;
      try{
        const document=await file.text();
        if(!valid())return;
        const v=await invoke('read_save_object_plan',{source:args,document});
        if(!valid())return;
        const saved=checkPlan(v,null,JSON.parse(document));
        picks.clear();for(const id of v.serials)picks.add(id);
        copyInput=saved;
        query.value='';filter.value='picked';fill();
        proofNote='已恢复 '+picks.size+' 项勾选'+(saved?'和复制落点':'')+'，未执行操作。';
        note(proofNote);
      }catch(e){if(valid())note(String(e?.message||e));}
      finally{loadPlan.disabled=false;}
    };
    function bindPlan(selection){
      const b=el('save-plan');
      if(!b)return;
      b.onclick=async()=>{
        if(!active()||!b.isConnected||b.disabled||rehearsal)return;
        const token=++planEpoch,valid=()=>active()&&b.isConnected&&token===planEpoch;
        b.disabled=true;
        try{
          const v=await invoke('export_save_object_plan',{source:args,selection});
          if(!valid())return;
          checkPlan(v,selection);
          proofNote='方案已回读核验 · '+v.path;
          note(proofNote);
          b.textContent='已保存';
        }catch(e){if(valid()){note(String(e?.message||e));b.disabled=false;}}
        finally{if(b.isConnected&&b.textContent!=='已保存')b.disabled=false;}
      };
    }
    function refreshPicks(){
      const bar=el('picks');
      bar.hidden=mode!=='objects'||!picks.size;
      el('try').textContent='演练取出 '+picks.size+' 项';
      el('try').disabled=!picks.size||!!rehearsal;
      for(const box of list.querySelectorAll('[data-sr-pick]')){
        const serial=objects[Number(box.dataset.srPick)].serial;
        box.checked=picks.has(serial);
        box.disabled=!box.checked&&picks.size>=512;
      }
    }
    function resetProof(clear=false){
      if(clear)planEpoch++;
      if(rehearsal){
        rehearsal.button.disabled=false;
        if(el('copy')&&rehearsal.button!==el('copy'))el('copy').disabled=rehearsal.copyDisabled;
        if(foot.textContent==='正在拆分并重新读取对象记录…')note(rehearsal.previous);
      }
      rehearsal=null;
      if(clear&&proofNote){
        if(foot.textContent===proofNote)note('序号只在当前文件中有效。重新勾选后需再次核对。');
        proofNote='';
      }
      refreshPicks();
    }
    list.addEventListener('change',e=>{
      if(!e.target.matches('[data-sr-pick]'))return;
      const o=objects[Number(e.target.dataset.srPick)];
      if(!o||!available(o))return;
      if(e.target.checked&&picks.size<512)picks.add(o.serial);else picks.delete(o.serial);
      copyInput=null;
      if(filter.value==='picked'){
        if(!picks.size)filter.value='';
        fill();
      }else{resetProof(true);resetDetail();}
    });
    el('discard').onclick=()=>{
      picks.clear();copyInput=null;
      if(filter.value==='picked'){filter.value='';fill();}
      else{resetProof(true);resetDetail();}
    };
    el('try').onclick=()=>runRecords(el('try'),null);
    el('area').onclick=()=>{
      if(!active()||pending||rehearsal||mode==='changes')return;
      if(mode!=='objects')switchMode('objects');
      if(detail.querySelector('.sr-area-panel'))return;
      resetProof(true);
      el('picks').hidden=true;
      for(const row of list.querySelectorAll('.active')){row.classList.remove('active');row.setAttribute('aria-pressed','false');}
      const visible=new Set([...list.querySelectorAll('[data-sr-object]')].map(n=>objects[+n.dataset.srObject].serial));
      window.CTWObjectArea({detail,map,objects,visible,picks,source:args,invoke,escape,
        current:()=>active()&&mode==='objects',close:()=>{refreshPicks();resetDetail();},apply:(ids,action)=>{
          const scoped=action==='copy'||action==='remove';
          if(!active()||mode!=='objects'||!ids.length||ids.length+(scoped?0:picks.size)>512)return;
          if(scoped)picks.clear();
          for(const id of ids)picks.add(id);
          copyInput=null;
          query.value='';filter.value='picked';fill();
          if(action==='remove')return runRecords(el('try'),null);
          if(action==='copy'){
            el('left').focus();
            note('仅复制本次选区的 '+ids.length+' 条记录。请填写落点或查找附近空位，再核对复制。');
            return;
          }
          note('已加入 '+ids.length+' 条，共勾选 '+picks.size+' 条。请核对序号，尚未取出对象或改变图层。');
        }});
    };
    // The upper-left corner belongs to the selected anchors, not a room
    // rectangle. Occupancy includes moving records captured in this file.
    function copyPanel(indices){
      const first=indices.map(i=>objects[i]);
      const x0=Math.min(...first.map(o=>o.col)),y0=Math.min(...first.map(o=>o.row));
      const maxX=map.width-1-Math.max(...first.map(o=>o.col))+x0;
      const maxY=map.height-1-Math.max(...first.map(o=>o.row))+y0;
      const field=(key,label,max)=>`<label>${label}<input id="sr-${key}" type="number" min="0" max="${max}" step="1" placeholder="0–${max}" aria-label="落点${label}"></label>`;
      detail.innerHTML=head('已勾选 '+indices.length+' 个对象','原范围左上角 '+coord({col:x0,row:y0})+' · 保留各自的相对位置')+
        '<div class="sr-tools sr-copy">'+field('left','列',maxX)+field('top','行',maxY)+
        '<button class="btn soft" id="sr-copy" disabled>复制演练</button></div>'+
        '<div class="sr-links"><button class="btn small" id="sr-nearest" title="从填写的坐标或所选对象起点出发，只找锚点和前景均为空的位置">查找附近空位</button></div>'+
        '<div id="sr-copy-result" role="status"></div><div id="sr-origins">'+roomObjects('原位置',indices)+'</div>';
      const left=el('left'),top=el('top'),button=el('copy'),output=el('copy-result');
      const occupied=new Map(objects.map(o=>[coord(o),o]));
      function destination(){
        if(rehearsal)resetProof(true);
        if(proofNote&&foot.textContent===proofNote)resetProof(true);
        button.disabled=true;
        el('origins').hidden=false;
        el('save-plan')?.remove();
        const col=left.valueAsNumber,row=top.valueAsNumber;
        if(!abs(col,maxX+1)||!abs(row,maxY+1)){
          output.textContent='填写新范围左上角，点击后核对复制。左下角可单独演练取出。';
          return;
        }
        const targets=new Set();
        for(const o of first){
          const k=coord({col:col+o.col-x0,row:row+o.row-y0}),existing=occupied.get(k);
          if(existing||targets.has(k)){
            output.textContent=k+(existing?' 已有 '+existing.name+' #'+existing.serial:' 有多个复制落点')+'，请调整位置或勾选项。';
            return;
          }
          targets.add(k);
        }
        button.disabled=false;
        output.textContent='锚点未冲突。点击后再核对整档、显示范围和原有图层。';
      }
      el('nearest').onclick=()=>{
        if(!active()||pending)return;
        const x=abs(left.valueAsNumber,maxX+1)?left.valueAsNumber:x0;
        const y=abs(top.valueAsNumber,maxY+1)?top.valueAsNumber:y0;
        const deltas=first.map(o=>(o.row-y0)*map.width+o.col-x0);
        if(new Set(deltas).size!==deltas.length)return note('所选对象有同格锚点，无法整体平移到互不重叠的位置。');
        const blocked=new Uint8Array(map.tiles.length);
        for(const o of objects)if(o.on_map)blocked[o.row*map.width+o.col]=1;
        let point=null,best=Infinity;
        for(let j=0;j<=maxY;j++)for(let i=0;i<=maxX;i++){
          const dist=(i-x)**2+(j-y)**2;
          if(dist>=best)continue;
          const base=j*map.width+i;
          if(deltas.some(d=>blocked[base+d]||map.tiles[base+d][0]!==65535))continue;
          point={col:i,row:j};best=dist;
        }
        if(!point)return note('未找到整组锚点和前景均为空的位置。');
        left.value=point.col;top.value=point.row;left.oninput();
        note('已定位到附近空位 '+coord(point)+'。仍需核对多格显示范围、地形和附属行为。');
      };
      if(copyInput){left.value=copyInput.left;top.value=copyInput.top;}
      left.oninput=top.oninput=()=>{
        planEpoch++;
        copyInput={left:left.value,top:top.value};
        destination();
      };
      button.onclick=()=>runRecords(button,null,{left:left.valueAsNumber,top:top.valueAsNumber});
      destination();
    }
    function showCopy(v,indices,origin){
      const shared=checkSplit(v?.selection,objects,indices,size),s=v.selection;
      const source=indices.map(i=>objects[i]);
      const x0=Math.min(...source.map(o=>o.col)),y0=Math.min(...source.map(o=>o.row));
      const occupied=new Set(objects.map(coord));
      const valid=(t,i)=>{
        const o=source[i];
        if(!t||t.id!==o.id||!abs(t.col,map.width)||!abs(t.row,map.height)||occupied.has(coord(t))||
           t.col!==origin.left+o.col-x0||t.row!==origin.top+o.row-y0)return false;
        occupied.add(coord(t));return true;
      };
      if(!Array.isArray(v.targets)||v.targets.length!==indices.length||!v.targets.every(valid)||
        v.preserved!==objects.length||v.total!==objects.length+indices.length||v.total>20000||v.restored!==true||
        !abs(v.extra_fields,indices.length+1)||v.copied_bytes!==s.selected_bytes||v.table_bytes!==s.original_bytes+s.selected_bytes)
        throw Error('复制落点、保留记录或回退结果不一致，请重读存档。');
      const full=v.whole;
      if(full&&(full.restored_sha256!==sha256||full.original!==v.preserved||full.inserted!==indices.length||
        full.tiles!==map.tiles.length||full.rooms!==rooms.length||full.inserted_bytes!==v.copied_bytes||
        !Array.isArray(full.positions)||full.positions.length!==indices.length||
        full.positions.some((p,i)=>p.serial!==source[i].serial||p.col!==v.targets[i].col||p.row!==v.targets[i].row||
          !Array.isArray(p.rect)||p.rect.length!==4||!p.rect.every(int))))throw Error('整档演练与原档或勾选对象不一致。');
      const lines=v.targets.map((t,i)=>{
        const from=source[i],pair=map.tiles[t.row*map.width+t.col];
        const flags=rooms.filter(r=>t.col>=r.bounds.col&&t.row>=r.bounds.row&&t.col<r.bounds.col+r.bounds.width&&t.row<r.bounds.row+r.bounds.height);
        const label=flags.length?' · 登记 '+flags.map(r=>r.index+1).join('、'):'';
        const p=full?.positions[i];
        const hint=p?`显示框 ${p.rect[2]-p.rect[0]+1}×${p.rect[3]-p.rect[1]+1} · 范围含前景 ${p.front} 格、其他锚点 ${p.other_anchors} 个、同批相交 ${p.same_batch} 个${p.clipped?' · 超出地图':''}`:'';
        return '<button class="btn" data-sr-locate="'+t.col+','+t.row+'">'+escape(from.name)+' #'+from.serial+' '+coord(from)+' → '+coord(t)+
          '<small>前景 '+escape(material(pair[0]))+' · 内层 '+escape(material(pair[1]))+label+'</small>'+(p?'<small>'+escape(hint)+'</small>':'')+'</button>';
      });
      el('origins').hidden=true;
      el('copy-result').innerHTML='<section id="sr-copy-proof"><div class="sr-stats">'+[[indices.length,'模拟复制'],[v.preserved,'保留原记录'],[shared.length,'原位同格保留']].map(([n,t])=>'<span><b>'+n+'</b>'+t+'</span>').join('')+'</div>'+
        '<p>临时表共 '+v.total+' 条。复制的 '+v.copied_bytes.toLocaleString()+' 字节已反向核对，原表逐字节还原。</p>'+
        (full?`<p id="sr-whole-rehearsal">整档逐字节还原 · ${full.tiles} 格 · ${full.rooms} 条登记 · ${full.residents} 名居民 · ${full.quests} 条任务。临时编号不导出，显示框只提示可能重叠。</p>`:
          v.whole_error?'<p class="gold">整档未通过 · '+escape(v.whole_error)+'</p>':'')+
        '<p class="help">附加行为 '+s.selected_behaviours+' 个 · 另带关联字段 '+v.extra_fields+' 条。只演练位置和记录，实际占地及关联效果未验证。</p>'+
        '<div class="sr-links">'+lines.join('')+'</div>'+(shared.length?roomObjects('原位同格保留',shared):'')+'</section>';
    }
    function bindRoomCopy(room){
      const select=el('scope'),start=el('layers-copy');
      const update=()=>{
        const mask=copyMask(room,p,map.width,select.value);
        const {front,inner,overlap,occupied}=mask.counts;
        el('layers-note').textContent='仅地图副本 · 清空 '+(front+inner)+' 层'+
          (overlap?'，跳过重叠 '+overlap+' 层':'')+(occupied?'，保留固定对象所在格 '+occupied+' 层':'')+'。独立对象全部保留。';
        start.disabled=!mask.marks.size;
        return mask;
      };
      select.onchange=update;update();
      start.onclick=()=>{
        if(!active()||!start.isConnected||start.disabled||rehearsal)return;
        const mask=update();
        if(!mask.marks.size)return;
        const state={key:room.template_key,query:query.value,filter:filter.value,mode,scroll:list.scrollTop,picks:[...picks]};
        options.editLayers({...mask,back:()=>{if(isCurrent())window.CTWSaveStructures(options,state);}});
      };
    }
    function bindPickedRoom(room,protection,intersection){
      const panel=el('picked-room');
      if(!panel)return;
      const ids=room.anchors.map(i=>objects[i].serial);
      if(!protection||typeof protection!=='object'||Array.isArray(protection)||
        Object.entries(protection).some(([n,s])=>!ids.includes(Number(n))||String(+n)!==n||typeof s!=='string'||!s)){
        panel.remove();return;
      }
      const records=room.anchors.map(i=>objects[i]);
      const overlaps=window.CTWRoomIntersection;
      const info=overlaps.available(intersection,room,p,map,protection),e=info?.evidence;
      const compare=e?`<div class="sr-cross">
        <label><input id="sr-joint-cross" type="checkbox">按两份模板区分重叠层</label>
        <details id="sr-cross-view"><summary>重叠 ${e.displaced+e.portal_only} 层 · 查看图示</summary>
          <div class="candidate-preview"></div></details></div>`:'';
      panel.innerHTML=`<summary></summary>${compare}
        <div class="sr-pick-tools"><div class="help" id="sr-joint-detail"></div>
          <button class="btn small soft" id="sr-joint-all">勾选可选项</button></div>
        <div class="sr-joint-list">${records.map(o=>`<label><input type="checkbox" data-sr-joint="${o.serial}" disabled>
          <span>${escape(o.name)} · #${o.serial} · ${o.col}, ${o.row}</span><small></small></label>`).join('')}</div>
        <div class="sr-layer-tools">
          <button class="btn soft" id="sr-joint-check" disabled>核对合并范围</button>
          <label><input id="sr-joint-keep" type="checkbox"> 保留原档</label>
          <button class="btn primary" id="sr-joint-save" disabled>导出整合副本</button></div>
        <div class="help" id="sr-joint-note" role="status"></div>
        <details id="sr-coverage" hidden><summary></summary>
          <div class="candidate-preview"></div>
          <div class="sr-pick-tools"><span class="help"></span><button class="btn small soft">定位此格</button></div>
        </details>`;
      const check=el('joint-check'),save=el('joint-save'),keep=el('joint-keep'),scope=el('scope'),hint=el('joint-note');
      const boxes=[...panel.querySelectorAll('[data-sr-joint]')];
      const cross=el('joint-cross'),view=el('cross-view');
      const all=el('joint-all'),chart=el('coverage'),figure=chart.querySelector('.candidate-preview');
      let verified=null;
      function display(result){
        verified=result;
        chart.hidden=!result;chart.open=false;figure.replaceChildren();
        chart.querySelector('summary').textContent=result?.title||'';
        chart.querySelector('span.help').textContent=result?.note||'';
      }
      chart.ontoggle=()=>{
        if(!current()||!chart.open||!verified){figure.replaceChildren();reveal();return;}
        overlaps.diagram(figure,verified,map,material,verified.entries,{...verified.view,locator:chart.querySelector('button')});
        chart.scrollIntoView({block:'nearest'});
      };
      const reason=o=>cross?.checked?info.blocked[o.serial]||'':
        protection[o.serial]||(o.rooms.length>1?'重叠登记，保留':'');
      const current=()=>active()&&panel.isConnected;
      const chosen=()=>new Set(boxes.filter((n,i)=>n.checked&&!reason(records[i])).map(n=>Number(n.dataset.srJoint)));
      const currentPlan=()=>{
        const picked=chosen(),evidence=cross?.checked?e:undefined,peer=evidence?.registration;
        const mask=copyMask(room,p,map.width,scope.value,picked,peer);
        return {picked,mask,evidence,released:copyMask(room,p,map.width,scope.value,new Set(),peer).counts.occupied-mask.counts.occupied};
      };
      let preview=null,busy=false;
      function state(){
        const {picked,mask,released}=currentPlan();
        const {front,inner,overlap,occupied}=mask.counts;
        const eligible=records.filter(o=>!reason(o)).length;
        panel.firstElementChild.textContent='图层与手选对象副本 · 可选 '+eligible+' / '+records.length+
          (e&&!cross.checked?' · 可核对重叠层':'');
        el('joint-detail').textContent=cross?.checked?overlaps.summary(e)+' 仍有固定对象的格子保留，归属未确认。':
          '仅清空匹配层。默认保留重叠登记和仍有固定对象的格子。结构归属未确认。';
        if(cross)cross.disabled=busy;
        all.hidden=eligible<2;
        all.disabled=busy||eligible>512;
        all.textContent=picked.size===eligible?'取消勾选':'勾选可选项';
        boxes.forEach((box,i)=>{
          const why=reason(records[i]);
          box.disabled=busy||!!why;
          box.parentElement.querySelector('small').textContent=why;
        });
        check.disabled=busy||!picked.size||!mask.marks.size;
        scope.disabled=busy;keep.disabled=busy;
        save.disabled=busy||!preview||preview.published;
        return !eligible?(e&&!cross.checked?'仅在本副本中可按模板区分重叠层。':'全部记录需要保留。可单独预览地图副本。'):
          !picked.size?'请逐条勾选。默认不取出任何对象。':
          !mask.marks.size?'本次没有可清空的匹配层。如只需取出对象，请使用对象页。':
          '合并副本 · 取出 '+picked.size+' 条，清空 '+(front+inner)+' 层（前景 '+front+'、内层 '+inner+'）'+
          (released?'，含手选对象腾出的 '+released+' 层':'')+(overlap?'，跳过重叠 '+overlap+' 层':'')+
          (occupied?'，保留其他固定对象所在格 '+occupied+' 层':'')+'。';
      }
      const reveal=()=>{
        if(!panel.open||!current()||chart.open)return;
        const first=scope.getBoundingClientRect(),last=(chart.hidden?hint:chart).getBoundingClientRect();
        const rect=detail.getBoundingClientRect(),margin=8;
        if(last.bottom>rect.bottom-margin)detail.scrollTop+=last.bottom-rect.bottom+margin;
        else if(first.top<rect.top+margin&&last.bottom-first.top<=detail.clientHeight-2*margin)
          detail.scrollTop-=rect.top-first.top+margin;
      };
      panel.ontoggle=reveal;
      const reset=()=>{preview=null;display(null);hint.textContent=state();reveal();};
      all.onclick=()=>{
        if(!current()||busy||all.disabled||all.hidden)return;
        const available=boxes.filter((_,i)=>!reason(records[i]));
        const select=available.some(n=>!n.checked);
        for(const box of available)box.checked=select;
        reset();
      };
      if(cross){
        cross.onchange=()=>{for(const box of boxes)box.checked=false;reset();};
        view.ontoggle=()=>{
          if(!current())return;
          const chart=view.querySelector('.candidate-preview');
          if(!view.open){chart.replaceChildren();return;}
          overlaps.diagram(chart,e,map,material,rooms[e.registration].members.map(i=>objects[i]));
          view.scrollIntoView({block:'nearest'});
        };
      }
      for(const box of boxes)box.onchange=reset;
      scope.addEventListener('change',reset);
      reset();
      function verify(v,expected,exporting){
        const fail=()=>{throw Error(v?.error||'逐格核对与手选对象结果不一致，未通过复核。');};
        const {picked,mask,released}=expected,doc=v?.project,plan=doc?.plan,grid=plan?.map,roomPlan=grid?.picked_room;
        const proof=roomPlan?.selection,sel=plan?.objects,hash=s=>typeof s==='string'&&/^[a-f0-9]{64}$/.test(s);
        if(v?.ok!==true||v.read_only!==true||v.verified_rollback!==true||!hash(v.revision)||
          doc?.format!=='ctw-save-project/1'||doc.file!==file||doc.source_sha256!==sha256||!hash(doc.copy_sha256)||doc.copy_sha256===sha256||
          !int(doc.changed_bytes)||!doc.changed_bytes||doc.tiles!==map.tiles.length||!Array.isArray(plan?.technology)||plan.technology.length||
          plan.inventory!==null||plan.residents!==undefined||!sel||!window.CTWSaveComparison.joint(doc)||
          sel.width!==map.width||sel.height!==map.height||sel.captured_ms!==modified_ms||
          sel.outside!==p.outside||sel.moving!==p.moving||sel.before.length!==fixed.length||!sel.before.every((o,i)=>sameAnchor(o,fixed[i]))||
          sel.selected.length!==picked.size||sel.selected.some(i=>!picked.has(fixed[i].serial))||
          grid?.format!=='ctw-map-copy/1'||grid.source_sha256!==sha256||grid.file!==file||!hash(grid.candidate_sha256)||
          grid.blocked!==null||grid.water!==0||grid.explored!==0||!Array.isArray(grid.steps)||grid.steps.length!==grid.clear_segments||
          grid.steps.length>8192||grid.front!==mask.counts.front||grid.inner!==mask.counts.inner||
          roomPlan?.template_key!==room.template_key||roomPlan.scope!==mask.scope||roomPlan.object_sha256!==sel.sha256||
          !overlaps.same(roomPlan.intersection,expected.evidence)||
          roomPlan.released_layers!==released||roomPlan.ownership_confirmed!==false||roomPlan.can_delete!==false||
          proof?.registration!==room.index||proof.scope!==mask.scope||proof.anchors_kept!==mask.anchors_kept||
          Object.entries(mask.counts).some(([k,n])=>proof[k]!==n)||Object.entries(mask.area).some(([k,n])=>proof.area?.[k]!==n))fail();
        const marks=new Set(mask.marks),cells=new Set();
        for(const s of grid.steps){
          const side=s.layer==='front'?0:s.layer==='inner'?1:-1;
          if(side<0||s.target!==65535||![s.top,s.bottom,s.left,s.right].every(int)||
            s.top<0||s.top>s.bottom||s.bottom>=map.height||s.left<0||s.left>s.right||s.right>=map.width)fail();
          for(let y=s.top;y<=s.bottom;y++)for(let x=s.left;x<=s.right;x++){
            const pos=y*map.width+x;
            if(!marks.delete(2*pos+side)||s.filter?.only!==map.tiles[pos][side])fail();
            cells.add(pos);
          }
        }
        if(marks.size||grid.cells!==cells.size)fail();
        if(!exporting)return coverageView(v.coverage,room,map,objects,expected,fail);
      }
      async function run(exporting){
        if(!current()||busy||exporting&&(!preview||preview.published))return;
        const before=currentPlan(),original=preview,retain=keep.checked;
        if(!before.picked.size||!before.mask.marks.size)return;
        busy=true;preview=null;state();
        if(!exporting)display(null);
        hint.textContent=exporting?'正在导出整合副本…':'正在按原档逐层重算并核对对象记录…';
        try{
          const result=exporting?await invoke('export_save_project',{source:{profile,slot,file,sha256},plan:original.project.plan,
            revision:original.revision,keep_original:retain}):
            await invoke('preview_picked_room',{source:args,template_key:room.template_key,scope:before.mask.scope,serials:[...before.picked],
              ...(before.evidence?{intersection:before.evidence.revision}:{})});
          if(!current())return;
          const next=currentPlan();
          if(next.mask.scope!==before.mask.scope||next.evidence!==before.evidence||
             [...next.picked].join()!==[...before.picked].join())throw Error('选择已变化，请重新核对。');
          const footprint=verify(result,before,exporting);
          if(exporting){
            const path=result.project_path?.replaceAll('\\','/'),dir=path?.slice(0,path.lastIndexOf('/'));
            if(!dir||path!==dir+'/save-project.json'||result.save_path?.replaceAll('\\','/')!==dir+'/'+file||
              (retain?result.original_path?.replaceAll('\\','/')!==dir+'/original/'+file:result.original_path!=null)||
              result.revision!==original.revision||result.project.copy_sha256!==original.project.copy_sha256)
              throw Error('导出文件与预览不一致，请重新核对。');
            preview={...original,published:true};
            hint.textContent='已导出 · '+result.save_path+(retain?' · 已保留原档':'')+'。游戏加载未验证。';
          }else{
            display(footprint);
            preview=result;
            hint.textContent=state()+' 已逐字节回退。'+(result.project.plan.map.retained_unused_ids?.length?'建议保留原档复核零用量材质。':'')+'仅导出新文件。';
          }
        }catch(e){if(current())hint.textContent=String(e?.message||e);}
        finally{busy=false;if(current()){state();reveal();}}
      }
      check.onclick=()=>run(false);
      save.onclick=()=>run(true);
    }
    function wholePanel(v,selection,r,shared){
      if(v==null)return '';
      const hash=x=>typeof x==='string'&&/^[0-9a-f]{64}$/.test(x);
      const fail=()=>{throw Error('整档核对结果与勾选内容不一致，请重新演练。');};
      if(v.ready===false){
        if(typeof v.reason!=='string'||!v.reason||!v.blocked||typeof v.blocked!=='object'||Array.isArray(v.blocked))fail();
        const entries=Object.entries(v.blocked);
        if(entries.some(([s,why])=>String(Number(s))!==s||!selection.serials.includes(Number(s))||typeof why!=='string'||!why))fail();
        const info=entries.length?'<details class="sr-more"><summary>需保留 '+entries.length+' 项 · 查看原因</summary>'+
          entries.map(([id,why])=>'<div class="help">#'+id+'　'+escape(why)+'</div>').join('')+'</details>':
          '<div class="help">'+escape(v.reason)+'</div>';
        const adjust=entries.length&&entries.length<selection.serials.length?
          '<button class="btn soft" id="sr-unpick-blocked">取消勾选受限项</button>':'';
        return '<div id="sr-whole" class="sr-layer-tools"><strong>整批未导出</strong>'+info+adjust+'</div>';
      }
      const a=v.proof,ids=selection.serials;
      if(v.ready!==true||!a||v.source_sha256!==sha256||!hash(v.copy_sha256)||v.copy_sha256===sha256||
        !hash(v.plan_sha256)||!hash(v.revision)||!Array.isArray(v.serials)||v.serials.length!==ids.length||
        ids.some((id,i)=>id!==v.serials[i])||a.removed!==ids.length||a.retained!==r.kept||
        a.same_cell_kept!==shared.length||a.removed_bytes!==r.selected_bytes||v.size!==size-r.selected_bytes||
        a.tiles!==map.width*map.height||a.rooms!==rooms.length||a.restored_sha256!==sha256||
        ![a.relocated_links,a.residents,a.creatures,a.quests,a.globals,v.inventory,v.technology].every(n=>int(n)&&n>=0)||
        !v.inventory||!v.technology||!a.creatures||!a.quests||!a.globals||!a.relocated_links)fail();
      return '<div class="sr-layer-tools" id="sr-whole">'+
        '<label class="copy-keep" title="另存当前世界的原档，自动保存后仍可复核"><input id="sr-whole-keep" type="checkbox">保留原档</label>'+
        '<button class="btn soft" id="sr-whole-export">导出对象副本</button>'+
        '<button class="btn" id="sr-whole-verify">复核副本…</button>'+
        '<button class="btn soft" id="sr-whole-trial">新建副本槽</button>'+
        '<span class="help">原档不变 · '+a.tiles.toLocaleString()+' 格未改动</span></div>'+
        '<details class="sr-more"><summary>整份存档逐字节还原通过</summary>'+
        '<div class="help">核对 '+a.residents+' 名居民、'+a.creatures+' 个生物、'+a.globals+' 个世界对象、'+a.quests+
        ' 条任务、'+v.inventory+' 条库存和 '+v.technology+' 项科技。已调整并回查 '+a.relocated_links+' 个记录边界。</div>'+
        '<code>'+v.copy_sha256+'</code></details>';
    }
    function bindWhole(v,selection,r,shared){
      if(!v)return;
      const unpick=el('unpick-blocked');
      if(unpick)unpick.onclick=()=>{
        if(!active()||!unpick.isConnected)return;
        for(const serial of Object.keys(v.blocked))picks.delete(Number(serial));
        copyInput=null;
        fill();
        note('剩余 '+picks.size+' 项。请核对勾选后重新演练。');
      };
      if(!v.ready)return;
      const save=el('whole-export'),verify=el('whole-verify'),retain=el('whole-keep');
      const trial=el('whole-trial');
      trial.onclick=()=>{
        if(verify.disabled||rehearsal||!save.isConnected)return;
        window.CTWTrialFrom({host,button:trial,invoke,current:()=>active()&&save.isConnected,
          origin:{kind:'removal',source:args,serials:selection.serials,revision:v.revision},copy:v.copy_sha256});
      };
      async function run(check){
        if(!active()||!save.isConnected||verify.disabled||rehearsal||(!check&&save.disabled))return;
        const token=++planEpoch,valid=()=>active()&&token===planEpoch&&save.isConnected;
        const previous=foot.textContent;
        const plan=el('save-plan'),disabled=plan.disabled,exported=save.disabled;
        const keep=!check&&retain.checked;
        save.disabled=verify.disabled=trial.disabled=plan.disabled=retain.disabled=true;
        note(check?'正在复核对象副本…':'正在按原档重算对象副本…');
        try{
          const resp=await invoke(check?'verify_save_object_copy':'export_save_object_copy',
            {source:args,serials:selection.serials,revision:v.revision,...(keep?{keep_original:true}:{})});
          if(!valid())return;
          if(check&&resp?.cancelled===true){note(previous);return;}
          const curr=resp?.whole_copy;
          wholePanel(curr,selection,r,shared);
          if(!resp?.ok||resp.live!==false||resp.read_only!==true||resp.executed!==false||
            resp.ownership_confirmed!==false||resp.can_delete!==false||typeof resp.save_path!=='string'||!resp.save_path||
            !window.CTWCopyFilesMatch({...resp,project_path:resp.plan_path},file,'save-object-plan.json',check?resp.original_path!=null:keep)||!curr?.ready||
            ['revision','copy_sha256','plan_sha256','inventory','technology'].some(k=>curr[k]!==v[k])||
            Object.keys(v.proof).some(k=>curr.proof[k]!==v.proof[k]))throw Error('副本与原档复算结果不一致。');
          proofNote=(check?'副本复核通过':'已导出独立副本')+(resp.original_path?' · 已保留原档':'')+' · '+resp.save_path;
          note(proofNote);
          if(!check)save.textContent='已导出';
        }catch(err){if(valid()){proofNote=String(err?.message||err);note(proofNote);}}
        finally{
          if(save.isConnected){
            save.disabled=exported||save.textContent==='已导出';
            retain.disabled=save.disabled;
            verify.disabled=trial.disabled=false;plan.disabled=disabled;
          }
        }
      }
      save.onclick=()=>run(false);
      verify.onclick=()=>run(true);
    }
    async function runRecords(button,room,copy=null){
      if(!active()||!button.isConnected||button.disabled||rehearsal)return;
      const indices=room?room.anchors:marked();
      if(!indices.length||indices.length>512||!indices.every(i=>available(objects[i])))return;
      const serials=indices.map(i=>objects[i].serial);
      const selection=room?{kind:'matched',template_key:room.template_key}:copy?{kind:'copy',serials,...copy}:{kind:'picked',serials};
      const token={button,previous:foot.textContent,copyDisabled:el('copy')?.disabled};
      planEpoch++;
      rehearsal=token;
      el('try').disabled=true;
      if(el('copy')){
        el('copy').disabled=true;
        el('save-plan')?.remove();
        el('origins').hidden=false;
        el('copy-result').textContent='正在核对记录…';
      }
      button.disabled=true;
      const pending=()=>active()&&button.isConnected&&rehearsal===token;
      note('正在拆分并重新读取对象记录…');
      try{
        const v=await invoke('rehearse_save_objects',{source:args,selection});
        if(!pending())return;
        const r=v?.result;
        if(!v?.ok||v.live!==false||v.read_only!==true||v.executed!==false||v.can_delete!==false||
          v.ownership_confirmed!==false||v.same_world_confirmed!==false||v.scope!==(room?'matched_layers_and_table':copy?'object_copy_only':'object_table_only')||(!room&&v.layers!==null)||
          v.source_sha256!==sha256||v.template_key!==(room?.template_key??null)||((room||copy)&&v.whole_copy!=null))
          throw Error(v?.error||'记录、序号或还原结果不一致，请重新读取存档。');
        const saveButton='<button class="btn soft" id="sr-save-plan" title="保存勾选及落点，供重新载入或对照后续全图">保存'+(copy?'复制':'取出')+'方案</button>';
        if(copy){
          showCopy(r,indices,copy);
          if(r.whole&&/^[0-9a-f]{64}$/.test(r.layout_revision)){
            const button=document.createElement('button');
            button.id='sr-layout-trial';button.className='btn soft';button.textContent='新建布局副本槽';
            button.title='将落点保存在独立布局中，保留全部游戏存档文件';
            button.onclick=()=>{
              if(rehearsal||!button.isConnected)return;
              window.CTWTrialFrom({host,button,invoke,current:()=>active()&&button.isConnected,
                origin:{kind:'layout',source:args,selection:{serials,...copy},revision:r.layout_revision}});
            };
            el('whole-rehearsal').after(button);
          }
          detail.querySelector('.sr-title').insertAdjacentHTML('beforeend',saveButton);
          bindPlan(selection);
          proofNote=(r.whole?'临时整档及对象表已回退。':'临时对象表已回退。')+'点击落点可查看原地图，未生成新存档。';
          note(proofNote);
          return;
        }
        const shared=checkSplit(r,objects,indices,size);
        const whole=room?'':wholePanel(v.whole_copy,selection,r,shared);
        if(room)checkOutline(v.layers,room,map,p);
        const again=room?'<button class="btn soft" data-sr-room="'+room.index+'">返回房间</button>':'<button class="btn soft" id="sr-back-copy">复制演练</button>';
        const copyTools=room&&options.editLayers&&!p.warning?
          '<div class="sr-layer-tools"><select id="sr-scope" aria-label="清空副本中的匹配图层"><option value="both">前景和内层</option><option value="front">仅前景</option><option value="inner">仅内层</option></select>'+
          '<button class="btn soft" id="sr-layers-copy">预览地图副本…</button><button class="btn" id="sr-anchor-list">核对匹配对象</button></div><div class="help" id="sr-layers-note"></div><details class="sr-more" id="sr-picked-room"></details>':'';
        detail.innerHTML=head(room?'结构演练':'对象表演练',room?'登记 '+(room.index+1)+' · 按匹配轮廓模拟':'仅勾选的存档序号',room?again:'<div class="sr-compare">'+saveButton+again+'</div>')+
          '<section id="sr-proof">'+(room?outlineProof(v.layers,material,escape,diffLink):'')+copyTools+'<div class="sr-stats">'+[[indices.length,'模拟取出'],[r.kept,'保留记录'],[shared.length,'同格保留对象']].map(([n,s])=>'<span><b>'+n+'</b>'+s+'</span>').join('')+'</div>'+
          whole+'<p>对象表两组均已重新读取，按原顺序合回后 '+r.original_bytes.toLocaleString()+' 字节完全一致。</p>'+
          '<p class="help">选中 '+r.selected_bytes.toLocaleString()+' 字节，含 '+r.selected_behaviours+' 个附加行为。共核对 '+r.verified_links+' 个记录边界。</p>'+
          roomObjects('模拟取出',indices)+(shared.length?roomObjects('同格保留',shared):'')+
          '<details class="sr-more"><summary>查看对象表摘要</summary><code>'+r.table_sha256+'</code></details></section>';
        detail.scrollTop=0;
        if(!room){bindPlan(selection);bindWhole(v.whole_copy,selection,r,shared);}
        if(copyTools){
          bindRoomCopy(room);
          bindPickedRoom(room,v.room_protection,v.intersection);
          el('anchor-list').onclick=()=>{
            switchMode('objects');
            filter.value='room-'+room.index;
            fill();
          };
        }
        if(el('back-copy'))el('back-copy').onclick=()=>{resetProof(true);resetDetail();};
        proofNote=room?'图层和对象表分别演练。未改动存档，未确认结构归属及游戏加载结果。':
          v.whole_copy?.ready?'仅从独立副本取出勾选对象。未确认结构归属及游戏加载结果。':
          '仅演练对象表。未改动存档或方块，未确认结构归属及游戏加载结果。';
        note(proofNote);
      }catch(e){if(pending()){
        proofNote=String(e?.message||e||token.previous);
        note(proofNote);
        if(el('copy-result'))el('copy-result').textContent=proofNote;
      }}
      finally{if(rehearsal===token)resetProof();}
    }
    function resetDetail(){
      detail.scrollTop=0;
      if(mode==='objects'&&picks.size){copyPanel(marked());return;}
      const summary=mode==='changes'?(backup.ok?
        '备份与所选存档按类型和坐标比较。位置改变会分别计入原位减少和新位置增加。':backup.error):
        mode==='objects'?'展开对象类型后选择一条记录，可查看登记关系并在存档地图定位。':'请选择左侧房间。逐层吻合的房间可查看前景、内层和匹配对象。';
      const stats=mode==='changes'&&backup.ok?[[backup.added,'位置增加'],[backup.removed,'位置减少'],[backup.renumbered,'原位换号']]:
        [[objects.length,'对象记录'],[p.shared_cells,'同格多对象'],[p.outside,'图外记录']];
      detail.innerHTML=`<div class="sr-intro"><div class="sr-stats">${stats.map(([n,l])=>'<span><b>'+n+'</b>'+l+'</span>').join('')}</div>
       <p>${escape(summary)}</p>${mode==='changes'&&backup.ok?'<p>登记 '+backup.before_rooms+' → '+backup.after_rooms+' · '+(backup.rooms_changed?'范围、类型或顺序有变化':'范围、类型和顺序相同')+'</p>':''}
       ${mode==='changes'&&backup.marker_changes?'<p class="gold">原位同号但标记变化 '+backup.marker_changes+' 条。可按标记变化筛选。</p>':''}
       ${p.warning?'<p class="gold">'+escape(p.warning)+'</p>':''}</div>`;
      if(mode==='objects'){
        detail.querySelector('.sr-intro').insertAdjacentHTML('beforeend','<button id="sr-spawn" class="btn soft">特殊对象排布…</button>');
        el('spawn').onclick=()=>window.CTWObjectTrial.open({host,invoke,detail,map,source:args,existing:objects.length,escape,note,active,close:resetDetail});
      }
    }

    function fill(){
      const q=query.value.toLowerCase().replaceAll('，',',').trim().split(/\s+/),f=filter.value;
      const where=o=>[coord(o),o.col+','+o.row,o.col,o.row];
      const links=o=>o.rooms.map(i=>'登记 '+(i+1)).join(' ');
      const name=(o,j)=>[o.name,o.id,'#'+o.serial,...where(o),...j].join(' ');
      const lines=[];
      let count=0,total=0;
      if(mode==='rooms'){
        total=rooms.length;
        for(const r of rooms){
          const b=r.bounds,t=r.template;
          if(f&&r.state!==f)continue;
          const text=[label(r),'登记 '+(r.index+1),'#'+(r.index+1),state[r.state],...where(b),t?.file,r.possible,...r.candidates.map(x=>x.file),
            ...r.members.map(k=>name(objects[k],[]))].join(' ');
          if(!matches(text,q))continue;
          lines.push(`<button class="sr-entry" data-sr-room="${r.index}">
            <b>${r.index+1}　${escape(label(r))}</b><span class="tag ${t?'gold':''}">${state[r.state]}</span>
            <small>${coord(b)} · ${b.width} × ${b.height} · 范围内 ${r.members.length} 个对象</small></button>`);
          count++;
        }
      }else if(mode==='objects'){
        total=objects.length;
        const groups=new Map();
        objects.forEach((o,i)=>{
          if((f==='picked'&&!picks.has(o.serial))||(f==='matched'&&!o.matched.length)||(f==='other'&&o.matched.length)||
            (f==='gate'&&!['portal','primal_portal'].includes(o.id))||
            (f.startsWith('room-')&&!o.matched.includes(Number(f.slice(5))))||
            (f==='outside'&&o.on_map)||(f==='moving'&&!o.moving)||(f==='shared'&&o.at_cell<2)||(f==='same'&&o.same<2)||
            !matches(name(o,[links(o)]),q))return;
          if(!groups.has(o.id))groups.set(o.id,[]);
          groups.get(o.id).push(i);
          count++;
        });
        const ordered=[...groups].sort((a,b)=>objects[a[1][0]].name.localeCompare(objects[b[1][0]].name,'zh-CN')||a[0].localeCompare(b[0]));
        for(const [id,indices] of ordered){
          lines.push(`<details class="sr-group" ${(query.value.trim()||f)&&count<=24?'open':''}><summary>
            <b>${escape(objects[indices[0]].name)}</b> <span class="tag">${indices.length}</span>
            <small>${escape(id)}</small></summary>${indices.map(i=>{
              const o=objects[i],status=!o.on_map?'图外':o.moving?'移动对象':o.same>1?'同名同格':o.at_cell>1?'同格':o.matched.length?'模板吻合':o.rooms.length?'登记范围内':'范围外';
              const check=available(o)?`<label><input type="checkbox" data-sr-pick="${i}" aria-label="勾选 ${escape(o.name)} #${o.serial}"></label>`:'';
              return `<div class="sr-record">${check}<button class="sr-entry" data-sr-object="${i}"><b>${coord(o)}　#${o.serial}</b><span class="tag">${status}</span></button></div>`;
            }).join('')}</details>`);
        }
      }else{
        total=changes.length;
        changes.forEach((o,i)=>{
          const a=o.before.length,b=o.after.length,changed=markerNote(o);
          const kind=a===b?o.before.every((n,i)=>n===o.after[i])?'marker':'serial':a<b?'plus':'minus';
          if((f&&f!==kind&&!(f==='marker'&&changed))||!matches([o.name,o.id,changed,...where(o),...o.before.concat(o.after).map(n=>'#'+n)].join(' '),q))return;
          lines.push(`<button class="sr-entry" data-sr-change="${i}"><b>${escape(o.name)}　${coord(o)}</b>
            <span class="tag">${kind==='marker'?'标记变化':(a===b?'序号变化':a+' → '+b)+(changed?' · 标记变化':'')}</span><small>${escape(o.id)}</small></button>`);
          count++;
        });
      }
      const empty=mode==='changes'&&!total?backup.ok?'备份和所选文件的对象位置、数量、序号及记录标记相同。':backup.error:'没有匹配记录';
      list.innerHTML=lines.join('')||'<p class="help">'+escape(empty)+'</p>';
      list.scrollTop=0;
      resetProof(true);
      el('count').textContent=count+' / '+total+(mode==='objects'?' 条 · '+list.querySelectorAll('details').length+' 类':' 条');
      resetDetail();
    }
    function switchMode(k){
      mode=k;
      el('history').hidden=mode==='objects'||!backup.ok||!window.CTWRoomDelta?.open;
      el('area').hidden=mode==='changes'||!fixed.length;
      el('area').textContent=mode==='rooms'?'框选复制或取出':'框选对象';
      loadPlan.hidden=mode!=='objects';
      nav.forEach(b=>{
        const hit=b.dataset.srMode===mode;
        b.classList.toggle('active',hit);
        b.setAttribute('aria-pressed',String(hit));
      });
      query.value='';
      const choices=mode==='rooms'?state:mode==='objects'?{picked:'已勾选',gate:'结构传送门',matched:'模板吻合',other:'未匹配模板',shared:'同格多对象',same:'同名同格',...(p.moving?{moving:'移动对象'}:{}),outside:'图外'}:
        {plus:'位置增加',minus:'位置减少',serial:'原位换号',...(backup.marker_changes?{marker:'同号标记变化'}:{})};
      filter.replaceChildren(new Option('全部',''),...Object.entries(choices).map(([key,title])=>new Option(title,key)));
      if(mode==='objects')for(const room of rooms)if(room.state==='matched')
        filter.add(new Option('登记 '+(room.index+1)+' · 匹配对象 '+room.anchors.length,'room-'+room.index));
      note(mode==='rooms'?(p.outside?'此存档含图外对象，无法建立完整全图基准。登记范围与模板吻合仅供定位。':
        p.moving?'本档有 '+p.moving+' 个移动对象，仅显示所在格，不参与结构匹配和全图基准。':
        '登记范围与模板吻合仅供定位。无法确认归属，不会移除方块或对象。'):
        '序号仅在各自文件中有效。同名同格或序号相同，均不能确认跨存档的实例身份。');
      fill();
    }
    const jump=o=>`<button class="btn soft" data-sr-locate="${o.col},${o.row}" ${o.on_map?'':'disabled'}>${o.on_map?'地图定位':'地图外'}</button>`;
    const objLink=i=>`<button class="btn" data-sr-object="${i}">${escape(objects[i].name)} ${coord(objects[i])} · #${objects[i].serial}</button>`;
    const roomLink=i=>`<button class="btn" data-sr-room="${i}">登记 ${i+1} · ${escape(label(rooms[i]))}</button>`;
    const head=(name,sub,action='')=>`<div class="sr-title"><div><h3>${escape(name)}</h3><span class="help">${escape(sub)}</span></div>${action}</div>`;
    function showObject(o,change){
      const refs=(label,buttons)=>buttons.length?`<div class="sr-links"><strong>${label}</strong>${buttons.join('')}</div>`:'';
      let lines=head(o.name,o.id+'　·　'+coord(o),jump(o));
      if(o.moving)lines+='<p class="gold">移动对象。坐标为保存时所在格，不作为结构锚点。</p>';
      if(!o.on_map)lines+='<p class="gold">原坐标在地图外，未移动到边缘。</p>';
      if(change){
        lines+=`<p>备份　${codes(o.before)}</p><p>所选　${codes(o.after)}</p>`;
        if(markerNote(o))lines+='<p class="gold">'+markerNote(o)+'。两份记录存在差异，无法确认实例身份。</p>';
      }else{
        lines+=`<p>存档序号 #${o.serial}　·　此位置 ${o.at_cell} 个对象　·　同类型 ${o.same} 个</p>`;
        if(['portal','primal_portal'].includes(o.id))lines+='<div id="sr-gate"><button class="btn soft" id="sr-gate-review">核对传送门部件</button></div>';
        if(o.same>1)lines+='<p class="gold">同名同格有多条记录，按对象序号分别列出。</p>';
        lines+=refs('模板锚点',o.matched.map(roomLink));
        lines+=refs('仅位于登记范围内',o.rooms.filter(i=>!o.matched.includes(i)).map(roomLink));
        if(!o.moving&&!o.rooms.length)lines+='<p>未处于任何房间的登记范围。</p>';
      }
      const others=objects.flatMap((v,i)=>v.col===o.col&&v.row===o.row&&v!==o?[objLink(i)]:[]);
      if(!change&&mode==='objects'&&picks.size)lines+='<div class="sr-links"><button class="btn soft" id="sr-back-copy">返回勾选的 '+picks.size+' 项</button></div>';
      detail.innerHTML=lines+refs(change?'所选文件此位置的对象':'同格其他对象',others);
      if(el('back-copy'))el('back-copy').onclick=resetDetail;
      if(el('gate-review'))el('gate-review').onclick=()=>reviewGate(o,el('gate'));
    }

    async function reviewGate(o,box){
      if(pending||!active())return;
      const here=()=>active()&&box.isConnected;
      const get=async()=>{
        const v=await invoke('review_saved_gate',{source:args,serial:o.serial});
        const g=v?.gate;
        if(!v?.ok||v.read_only!==true||v.live!==false||v.source_sha256!==sha256||v.game_active!==null||
          g?.serial!==o.serial||g.id!==o.id||g.col!==o.col||g.row!==o.row||
          !Array.isArray(g.parts)||g.parts.length!==5||g.parts.some((p,i)=>p.id!==o.id+'_block'+(i+1)||typeof p.present!=='boolean')||
          v.installed!==g.parts.filter(p=>p.present).length||!Array.isArray(v.inventory)||v.inventory.length!==5)
          throw Error(v?.error||'传送门来源或部件信息不一致。');
        if(v.project&&(v.project.format!=='ctw-gate-copy/1'||!v.catalog||!g.can_project||v.installed!==0||
          !/^[a-f0-9]{64}$/.test(v.revision)||! /^[a-f0-9]{64}$/.test(v.project.copy_sha256)||
          v.project.file!==file||v.project.source_sha256!==sha256||v.project.changed_bytes!==6||
          v.project.verified_rollback!==true||v.project.game_verified!==false||v.project.inventory_changed!==false||
          v.project.after?.serial!==o.serial||v.project.after.grouped!==true||
          !g.parts.every((p,i)=>v.project.after.parts[i].present===true&&v.project.after.parts[i].id===p.id)))
          throw Error('传送门副本未通过回读，请重新选择存档。');
        return v;
      };
      try{
        box.querySelector('button').disabled=true;
        note('正在核对同格记录、目录和库存…');
        const v=await get();if(!here())return;
        const old=v.backup?.ok?v.backup.gate:null;
        const flag=v=>v===true?'有':v===false?'无':'待确认';
        if(old&&(old.id!==o.id||old.col!==o.col||old.row!==o.row||v.backup.sha256!==backup.sha256||
          v.gate.parts.some((p,i)=>p.id!==old.parts?.[i]?.id)))throw Error('同名备份已变化，请重新读取。');
        box.innerHTML=`<p><b>已装标记 ${v.installed} / 5</b>　组合标记 ${flag(v.gate.grouped)}　${v.catalog?'目录一致':'目录未确认'}</p>
          <table class="v2-table"><thead><tr><th>部件</th><th>备份同格</th><th>所选</th><th>库存</th></tr></thead><tbody>
          ${v.gate.parts.map((p,i)=>`<tr><td>${escape(p.id)}</td><td>${flag(old?.parts[i]?.present)}</td><td>${flag(p.present)}</td><td>${v.inventory[i]??'未知'}</td></tr>`).join('')}</tbody></table>
          <p class="help">库存与已装标记分开统计。备份仅按同类型同格对照，无法确认是同一实例或已经可以通行。</p>
          ${v.project?`<div class="sr-links"><button class="btn soft" id="sr-gate-save">导出补齐副本…</button>
            <button class="btn" id="sr-gate-check">核对副本</button><input type="file" accept=".sav" hidden id="sr-gate-file"></div>
            <div class="sr-links" id="sr-gate-approval" hidden><label><input id="sr-gate-keep" type="checkbox">保留原档</label>
            <button class="btn" id="sr-gate-cancel">取消</button><button class="btn primary" id="sr-gate-confirm">确认导出</button></div>`:
            `<p class="gold">${escape(v.reason||'只支持读取')}</p>`}`;
        note(v.backup.ok?'部件对照完成，未改变存档和本局。':v.backup.error);
        if(!v.project)return;
        const approve=b=>{el('gate-approval').hidden=!b;el('gate-save').hidden=el('gate-check').hidden=b;};
        el('gate-save').onclick=()=>{approve(true);note('仅在独立副本补齐 5 个部件标记及组合标记。不会消耗库存，未验证游戏加载或激活。');};
        el('gate-cancel').onclick=()=>{approve(false);note('已取消导出。');};
        const process=async selected=>{
          if(!here()||pending)return;
          const keep=el('gate-keep').checked;
          pending=true;box.querySelectorAll('button,input').forEach(b=>b.disabled=true);
          try{
            if(selected){
              await window.CTWCopyDigest(selected,size,sha256,v.project.copy_sha256);
              if(!here())return;
              if((await get()).revision!==v.revision)throw Error('原档或目录已变化。');
              if(here())note('副本与当前预览逐字节一致，未验证游戏内激活。');
            }else{
              const r=await invoke('export_saved_gate_copy',{source:args,serial:o.serial,revision:v.revision,keep_original:keep});
              if(!here())return;
              if(!r?.ok||r.live!==false||r.read_only!==true||r.source_sha256!==sha256||r.revision!==v.revision||
                r.copy_sha256!==v.project.copy_sha256||r.verified_rollback!==true||!window.CTWCopyFilesMatch(r,file,'gate-project.json',keep))
                throw Error(r?.error||'返回的目录或摘要与预览不符。');
              approve(false);el('gate-save').hidden=true;note('传送门副本已导出 · '+r.save_path);
            }
          }catch(e){if(here())note(String(e?.message||e));}
          finally{pending=false;if(here())box.querySelectorAll('button,input').forEach(b=>b.disabled=false);}
        };
        el('gate-confirm').onclick=()=>process(null);
        el('gate-check').onclick=()=>el('gate-file').click();
        el('gate-file').onchange=e=>{const f=e.target.files?.[0];e.target.value='';if(f)process(f);};
      }catch(e){if(here()){note(String(e?.message||e));const b=box.querySelector('button');if(b)b.disabled=false;}}
    }

    function roomObjects(text,indices){
      const links=indices.map(objLink).join('');
      return indices.length>3?
        `<details class="sr-more"><summary>${text}（${indices.length}）</summary><div class="sr-links">${links}</div></details>`:
        `<div class="sr-links"><strong>${text}</strong>${links}</div>`;
    }
    // A later disk file can be copied with only its newly filled sides
    // removed. The original byte pair is rechecked on every explicit action.
    function bindAddedCopy(room,result,earlier,bytes){
      const section=document.querySelector('.room-history[data-disk] .disk-records');
      const {split}=result.records,changes=result.changes,held=split?result.records.protected:{};
      if(!section||!result.comparable||!held||Array.isArray(held)||typeof held!=='object')return;
      const candidates=(split?.selected||[]).map(o=>objects.find(v=>v.serial===o.serial));
      if(candidates.some(o=>!o)||Object.entries(held).some(([k,v])=>
        !candidates.some(o=>String(o.serial)===k)||typeof v!=='string'||!v))return;
      const panel=document.createElement('details');
      panel.className='sr-added';
      const count=candidates.filter(o=>!held[o.serial]).length;
      if(!changes.added&&!count)return;
      const available=serials=>{
        const {marks}=copyMask(room,p,map.width,'both',new Set(serials)),b=room.bounds;
        return changes.layers.some(([i,k,old])=>old===null&&
          marks.has(2*((b.row+Math.floor(i/b.width))*map.width+b.col+i%b.width)+k));
      };
      const modes=[];
      if(changes.added&&count&&available(candidates.filter(o=>!held[o.serial]).map(o=>o.serial)))
        modes.push(['joint','新增层和手选对象']);
      if(changes.added&&available([]))modes.push(['layers','仅回退新增层']);
      if(count)modes.push(['objects','仅取出手选对象']);
      if(!modes.length){
        const reason=document.createElement('p');
        reason.className='help';
        reason.textContent='新增层均在重叠登记或固定对象所在格，全部保留。';
        section.before(reason);
        return;
      }
      const title=modes.length===1?modes[0][1]:'回退新增内容';
      const totals=[changes.added?changes.added+' 层':'',candidates.length?'可选对象 '+count+' / '+candidates.length:''].filter(Boolean);
      panel.innerHTML=`<summary>${title} · ${totals.join(' · ')}</summary>
        <div><p>较早存档已有的层全部保留。仅导出独立副本，结构归属未确认。</p>
        <div class="sa-options"><select aria-label="选择回退内容" data-sa-mode>${modes.map(([key,label])=>
          `<option value="${key}">${label}</option>`).join('')}</select>
        <select aria-label="选择要回退的新增层" data-sa-scope><option value="both">新增前景和内层</option>
          <option value="front">仅新增前景</option><option value="inner">仅新增内层</option></select></div>
        <div class="sa-choices">${candidates.map(o=>`<label><input type="checkbox" data-sa-serial="${o.serial}">
          <span>${escape(o.name)} · #${o.serial} · ${o.col}, ${o.row}${held[o.serial]?'<br>'+escape(held[o.serial]):''}</span></label>`).join('')}</div>
        <label class="sa-keep" title="另存较早存档和当前原档，之后可用它们复核重进后的变化">
          <input type="checkbox" data-sa-keep>保留两份来源，供后续复核</label>
        <div class="sa-buttons"><button class="btn soft" data-sa-check disabled>核对范围</button>
          <button class="btn" data-sa-verify hidden>核对副本…</button>
          <input type="file" accept=".sav" data-sa-file hidden>
          <button class="btn primary" data-sa-export disabled>导出回退副本</button></div>
        <p data-sa-note role="status"></p></div>`;
      section.before(panel);
      const q=k=>panel.querySelector('[data-sa-'+k+']'),boxes=[...panel.querySelectorAll('[data-sa-serial]')];
      const check=q('check'),save=q('export'),status=q('note'),scope=q('scope');
      const inspect=q('verify'),input=q('file'),keep=q('keep'),mode=q('mode'),choices=panel.querySelector('.sa-choices');
      let busy=false,preview=null;
      const current=()=>isCurrent()&&panel.isConnected;
      const selected=()=>mode.value==='layers'?[]:boxes.filter(box=>box.checked).map(box=>Number(box.dataset.saSerial)).sort((a,b)=>a-b);
      function controls(){
        const layers=mode.value==='layers',records=mode.value==='objects';
        mode.hidden=modes.length===1;
        mode.disabled=busy||mode.hidden;
        mode.parentElement.hidden=mode.hidden&&records;
        choices.hidden=layers||!boxes.length;
        boxes.forEach((box,i)=>box.disabled=busy||layers||!!held[candidates[i].serial]);
        scope.hidden=records;scope.disabled=busy||records;
        keep.disabled=busy||!!preview?.published;
        check.disabled=busy||!layers&&!selected().length;
        save.disabled=busy||!preview||preview.published;
        inspect.hidden=!preview&&!busy;inspect.disabled=busy||!preview;
      }
      function reset(){
        preview=null;controls();
        status.textContent=mode.value==='layers'?'全部对象和固定对象所在格保留。核对后才能导出。':selected().length?
          '已选 '+selected().length+' 条。核对后才能导出。':'请逐条勾选要取出的新增对象。';
      }
      for(const box of boxes)box.onchange=reset;
      mode.onchange=()=>{
        if(mode.value==='layers')boxes.forEach(box=>box.checked=false);
        if(mode.value==='objects')scope.value='both';
        reset();
      };
      scope.onchange=reset;reset();
      const verify=(v,serials,side,kind)=>{
        const s=v?.summary,l=s?.selection,proof=s?.proof,b=room.bounds;
        const hash=x=>typeof x==='string'&&/^[0-9a-f]{64}$/.test(x);
        const fail=()=>{throw Error(v?.error||'新增图层、手选对象或回退结果与两份存档不一致。');};
        const mask=copyMask(room,p,map.width,side,new Set(serials));
        if(v?.ok!==true||v.read_only!==true||v.live!==false||v.executed!==false||v.verified_rollback!==true||
          !hash(v.revision)||s?.format!=='ctw-added-room/1'||s.file!==file||s.source_sha256!==sha256||
          s.source_ms!==modified_ms||s.earlier_ms!==earlier.modified_ms||s.earlier_sha256!==earlier.sha256||
          s.template_key!==room.template_key||s.label!==mask.label||s.can_delete!==false||s.ownership_confirmed!==false||s.same_world_confirmed!==false||
          !hash(s.copy_sha256)||s.copy_sha256===sha256||!hash(s.grid_sha256)||
          (s.grid_sha256===sha256)!==(kind==='objects')||(s.mode===undefined?'joint':s.mode)!==kind||
          JSON.stringify(s.serials)!==JSON.stringify(serials)||l?.registration!==room.index||l.scope!==side||
          l.anchors_kept!==room.anchors.length-serials.length||Object.entries(mask.area).some(([k,n])=>l.area?.[k]!==n)||
          ![l.front,l.inner,l.overlap,l.occupied,l.unselected,s.cells,s.released_layers,s.size].every(n=>int(n)&&n>=0)||
          l.front+l.inner+l.overlap+l.occupied+l.unselected!==changes.added||
          !Array.isArray(s.steps)||s.steps.length>8192||!s.size||
          (kind==='joint'?s.mode!==undefined||s.preserved_objects!==undefined:s.preserved_objects!==objects.length-serials.length))fail();
        if(kind==='layers'){
          if(proof!==null||serials.length||s.size!==size||s.copy_sha256!==s.grid_sha256)fail();
        }else if(!serials.length||proof?.removed!==serials.length||
          proof.retained!==objects.length-serials.length||proof.tiles!==map.tiles.length||
          proof.restored_sha256!==s.grid_sha256||!int(proof.removed_bytes)||proof.removed_bytes<96*serials.length||
          proof.removed_bytes+s.size!==size)fail();
        if(kind==='objects'){
          if(side!=='both'||s.cells||s.steps.length||s.released_layers||l.unselected!==changes.added)fail();
          return;
        }
        const allowed=new Map(),cells=new Set(),picked=new Set(candidates.filter(o=>serials.includes(o.serial)).map(o=>o.row*map.width+o.col));
        let excluded=0;
        for(const [i,k,old,id] of changes.layers){
          if(old!==null)continue;
          if(side!=='both'&&side!==(k?'inner':'front')){excluded++;continue;}
          const pos=(b.row+Math.floor(i/b.width))*map.width+b.col+i%b.width;
          if(mask.marks.has(2*pos+k))allowed.set(2*pos+k,id);
        }
        let front=0,inner=0,released=0;
        for(const t of s.steps){
          const k=t?.layer==='front'?0:t?.layer==='inner'?1:-1;
          if(k<0||t.target!==65535||!abs(t.filter?.only,65535)||Object.keys(t.filter).length!==1||
            ![t.left,t.right,t.top,t.bottom].every(n=>int(n)&&n>=0)||t.left>t.right||t.top>t.bottom||
            t.right>=map.width||t.bottom>=map.height)fail();
          for(let y=t.top;y<=t.bottom;y++)for(let x=t.left;x<=t.right;x++){
            const i=y*map.width+x;
            if(allowed.get(2*i+k)!==t.filter.only||!allowed.delete(2*i+k))fail();
            cells.add(i);if(k)inner++;else front++;if(picked.has(i))released++;
          }
        }
        if(l.unselected!==excluded||!cells.size||s.cells!==cells.size||l.front!==front||l.inner!==inner||s.released_layers!==released)fail();
      };
      async function run(exporting,candidate=null){
        if(busy||!current()||(exporting||candidate)&&!preview||exporting&&preview.published)return;
        const kind=mode.value,serials=selected(),side=scope.value,prior=preview,retain=exporting&&keep.checked;
        if(!modes.some(([k])=>k===kind)||kind!=='layers'&&!serials.length||serials.some(id=>held[id]))return;
        busy=true;preview=null;controls();
        status.textContent=exporting?'正在重新核对并导出…':candidate?'正在复核所选副本与两份存档…':'正在逐层检查较早存档和当前存档…';
        try{
          if(candidate){
            try{await window.CTWCopyDigest(candidate,prior.summary.size,sha256,prior.summary.copy_sha256);}
            catch(e){preview=prior;throw e;}
            if(!current())return;
          }
          const payload=packet(args,room,earlier,bytes,{scope:side,serials,revision:exporting?prior.revision:null,
            ...(kind==='joint'?{}:{mode:kind}),...(retain?{keep_sources:true}:{})});
          const v=await invoke(exporting?'export_added_room_copy':'preview_added_room_copy',payload);
          if(!current())return;
          if(mode.value!==kind||selected().join()!==serials.join()||scope.value!==side)throw Error('选择已变化，请重新核对。');
          verify(v,serials,side,kind);
          if((candidate||exporting)&&(v.revision!==prior.revision||JSON.stringify(v.summary)!==JSON.stringify(prior.summary)))
            throw Error('副本与本次重算结果不一致，请重新核对。');
          if(candidate){
            preview=prior;
            status.textContent='所选副本的 SHA-256 与两份存档重算结果一致。未验证游戏加载。';
          }else if(exporting){
            if(retain?v.kept_sources!==true:v.kept_sources!==undefined)throw Error('保留来源的结果与当前选择不一致，请重新核对。');
            const path=v.save_path?.replaceAll('\\','/'),dir=path?.slice(0,path.lastIndexOf('/'));
            if(!dir||path!==dir+'/'+file||v.plan_path?.replaceAll('\\','/')!==dir+'/added-room.json')throw Error('导出目录与预览不一致。');
            preview={...prior,published:true};
            status.textContent='已导出并读回 · '+v.save_path+(retain?'。已保留两份来源，可从存档页复核。':'。')+'游戏加载未验证。';
          }else{
            const s=v.summary,l=s.selection;
            const target=[l.front?'前景 '+l.front+' 层':'',l.inner?'内层 '+l.inner+' 层':''].filter(Boolean).join('和');
            const skipped=l.overlap+l.occupied;
            status.textContent=kind==='objects'?'仅取出手选新增对象 '+serials.length+' 条，全部图层保留。':
              (kind==='layers'?'保留全部对象':'取出 '+serials.length+' 条')+' · 仅清空新增'+target+
              '。保留原有及替换 '+(changes.unchanged+changes.replaced)+' 层'+(skipped?'，跳过重叠或占用 '+skipped+' 层':'')+'。';
            preview=v;
          }
        }catch(e){if(current())status.textContent=String(e?.message||e);}
        finally{busy=false;if(current()){controls();status.scrollIntoView({block:'nearest'});}}
      }
      check.onclick=()=>run(false);save.onclick=()=>run(true);
      inspect.onclick=()=>{if(current()&&preview&&!busy)input.click();};
      input.onchange=()=>{const candidate=input.files?.[0];input.value='';if(candidate)run(false,candidate);};
    }
    function bindPair(room){
      const choose=el('choose'),input=el('earlier'),bak=el('backup');
      if(!choose)return;
      const valid=()=>active()&&choose.isConnected;
      async function compare(file){
        if(!valid()||pending||(!file&&unavailable))return;
        baseline.disabled=choose.disabled=bak.disabled=pending=true;
        note('正在重新核对所选房间、对象和两次存档…');
        try{
          const [earlier,bytes]=file?await earlierFile(file,map):
            [{backup:true,sha256:backup.sha256,size:backup.size,modified_ms:backup.modified_ms},new Uint8Array()];
          if(!valid())return;
          const result=await invoke('review_save_room_pair',packet(args,room,earlier,bytes));
          if(!valid())return;
          const state={key:room.template_key,query:query.value,filter:filter.value,mode,scroll:list.scrollTop};
          if(result?.ok)verifyRecords(result,room,map,objects);
          generations.showDisk(result,map,room,earlier,objects,()=>{
            if(isCurrent())window.CTWSaveStructures(options,state);
            else document.querySelector('.room-history[data-disk]')?.closest('.dialog-overlay')?.remove();
          });
          bindAddedCopy(room,result,earlier,bytes);
        }catch(e){if(valid())note(String(e?.message||e));}
        finally{pending=baseline.disabled=choose.disabled=false;bak.disabled=!!unavailable;}
      }
      choose.onclick=()=>{if(valid()&&!pending)input.click();};
      input.onchange=()=>{const file=input.files?.[0];input.value='';if(file)compare(file);};
      bak.disabled=!!unavailable;
      bak.title=unavailable||'与同目录 .sav.bak 逐层对照';
      bak.onclick=()=>compare(null);
    }
    const materialNames=new Map(map.materials.map(m=>[m.name,m.title]));
    function diffLink(d,kind,description,category){
      return '<button class="sr-diff" data-sr-locate="'+d.col+','+d.row+'" data-diff-kind="'+category+
        '" title="在存档地图上定位这一格"><b>'+coord(d)+' · '+escape(kind)+'</b><span>'+description+'</span><i>定位 ↗</i></button>';
    }
    function candidateLines(c){
      const materialName=n=>escape(n==null?'空':materialNames.get(n)||n);
      const labels={missing:'缺少',duplicate:'同格重复',other:'其他对象',elsewhere:'同类异位'};
      const parts=c.differences.map(d=>{
        const sample=backup.ok?backup.candidate_layers[sideKey(d,map.width)]:undefined;
        const hint=sample===undefined?'':sample===d.actual?' · 与备份相同':
          ' · 备份 '+materialName(sample);
        return diffLink(d,d.layer==='inner'?'内层':'前景','模板 '+(d.expected?materialName(d.expected):'未知')+
          ' · 当前 '+materialName(d.actual)+hint,'layer');
      });
      const o=c.object_review;
      for(const d of o.details)if(d.state!=='matched'){
        parts.push(diffLink(d,labels[d.state],escape(d.name||d.id)+(d.count>1?' × '+d.count:''),'object'));
      }
      if(o.locations>o.details.length)parts.push('<p>对象明细只列前 '+o.details.length+' 个位置，共 '+o.locations+' 个。</p>');
      if(!o.expected)parts.unshift('<p>无固定锚点，仅核对图层。附近对象不计入结构。</p>');
      if(o.unresolved)parts.unshift('<p>另有 '+o.unresolved+' 条模板对象坐标无效，未计入位置核对。此房间仅作候选。</p>');
      return parts.join('')||'<p>没有单项差异，仍无法唯一确定模板。</p>';
    }
    function showRoom(r){
      const b=r.bounds,t=r.template,other=r.members.filter(j=>!r.anchors.includes(j));
      const actions=t&&canCapture?`<div class="sr-compare"><button class="btn" id="sr-choose">对照较早存档…</button>
        <input type="file" id="sr-earlier" accept=".sav,.bak" hidden>
        <button class="btn soft" id="sr-backup">对照备份</button></div>`:'';
      let html=head((r.index+1)+' · '+label(r),state[r.state]+'　·　起点 '+coord(b)+'　·　'+b.width+' × '+b.height,actions);
      if(t){
        const cells=t.front_only+t.inner_only+t.both;
        html+=`<p class="sr-summary">${escape(variant(t))}　·　${cells} 格 / ${cells+t.both} 层　·　另有 ${t.other_layers} 层未计入</p>
          <div class="sr-key"><span>前景 ${t.front_only+t.both}</span><span>内层 ${t.inner_only+t.both}</span><span>未计入</span><span>匹配对象 ${r.anchors.length}</span></div>
          <div class="sr-chart"><canvas id="sr-mask" tabindex="0" aria-label="匹配图层示意，左为前景，右为内层。使用方向键逐格核对。"></canvas></div>
          <div id="sr-point"><small></small><div class="sr-compare">
            <button class="btn" id="sr-room-try" title="分别核对匹配图层和固定对象，保留留白与同格其他内容">结构演练</button>
            <button class="btn soft" id="sr-go">地图定位</button></div></div>
          ${roomObjects('匹配对象',r.anchors)}`;
      }else{
        html+='<p>'+(r.candidates.length?'展开候选逐格核对。左半为前景，右半为内层，灰色为未计入的方块。仅供定位，未确认归属。':'登记范围只用于查找。没有确认的逐层轮廓。')+'</p>';
        if(r.possible)html+='<p>仅对象位置吻合 · '+escape(r.possible)+'</p>';
        for(const c of r.candidates){
          const o=c.object_review;
          html+=`<details class="sr-candidate"><summary>${escape(variant(c))} · 图层 ${c.matched} / ${c.total} · ${o.expected?'对象 '+o.matched+' / '+o.expected:'无固定锚点'}</summary>
            <div class="candidate-preview"></div>${candidateLines(c)}
          </details>`;
        }
      }
      if(other.length)html+=roomObjects('登记范围内未计入的对象',other);
      detail.innerHTML=html;
      if(!t){
        detail.querySelectorAll('.sr-candidate').forEach((card,index)=>{
          const item=r.candidates[index],host=card.querySelector('.candidate-preview');
          card.ontoggle=()=>{
            if(!card.isConnected)return;
            if(!card.open){host.replaceChildren();return;}
            const proof=window.CTWCandidateLayers.verify(item,map);
            if(!proof){host.textContent='候选图层与地图不一致，请重新读取。';return;}
            window.CTWCandidateLayers.draw(host,item,proof,{objects:r.members.map(i=>objects[i]),
              map,material,title:n=>materialNames.get(n)||n,locate:(x,y)=>{if(active())locate(x,y);}});
          };
        });
        return;
      }
      bindPair(r);
      el('room-try').onclick=e=>runRecords(e.currentTarget,r);
      const c=el('mask'),ctx=c.getContext('2d'),unit=Math.min(28,Math.floor(4000/Math.max(b.width,b.height)));
      c.width=b.width*unit;c.height=b.height*unit;
      const cellObjects=new Map();
      for(const i of r.members){
        const o=objects[i],k=(o.row-b.row)*b.width+o.col-b.col;
        if(!cellObjects.has(k))cellObjects.set(k,[]);
        cellObjects.get(k).push(i);
      }
      const buffer=document.createElement('canvas');
      buffer.width=c.width;buffer.height=c.height;
      const bg=buffer.getContext('2d');
      for(let y=0;y<b.height;y++)for(let x=0;x<b.width;x++){
        const pair=map.tiles[(y+b.row)*map.width+x+b.col],bits=Number(t.layers[y][x]);
        for(let side=0;side<2;side++){
          bg.fillStyle=(bits&(1<<side))?(side?'#559cc1':'#d7a253'):pair[side]===65535?'#1b2025':'#575f69';
          bg.fillRect((x+side/2)*unit,y*unit,unit/2-1,unit-1);
        }
        const ids=cellObjects.get(y*b.width+x);
        if(!ids)continue;
        bg.beginPath();bg.arc((x+.5)*unit,(y+.5)*unit,unit*.23,0,2*Math.PI);
        bg.fillStyle=ids.some(i=>r.anchors.includes(i))?'#8beecc':'#a7aeb9';
        bg.fill();bg.strokeStyle='#202830';bg.lineWidth=1.6;bg.stroke();
      }
      let x=objects[r.anchors[0]].col-b.col,y=objects[r.anchors[0]].row-b.row;
      function point(a,d){
        x=Math.max(0,Math.min(b.width-1,a));y=Math.max(0,Math.min(b.height-1,d));
        ctx.drawImage(buffer,0,0);
        ctx.strokeStyle='#ffffff';ctx.lineWidth=2;ctx.strokeRect(x*unit+1,y*unit+1,unit-2,unit-2);
        const col=x+b.col,row=y+b.row,pair=map.tiles[row*map.width+col],bits=Number(t.layers[y][x]);
        const layers=pair.map((id,i)=>(i?'内层 ':'前景 ')+material(id)+(id!==65535&&!(bits&(1<<i))?'（未计入）':''));
        const names=(cellObjects.get(y*b.width+x)||[]).map(i=>objects[i].name).join('、');
        el('point').querySelector('small').textContent=[coord({col,row}),...layers,names].filter(Boolean).join(' · ');
        el('go').dataset.srLocate=col+','+row;
      }
      point(x,y);
      c.onpointermove=c.onclick=e=>{
        const rect=c.getBoundingClientRect();
        point(Math.floor((e.clientX-rect.left)*b.width/rect.width),Math.floor((e.clientY-rect.top)*b.height/rect.height));
      };
      c.onkeydown=e=>{
        const d={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[e.key];
        if(d){e.preventDefault();e.stopPropagation();point(x+d[0],y+d[1]);}
      };
    }
    query.oninput=fill;filter.onchange=fill;
    host.addEventListener('click',e=>{
      const b=e.target.closest('button');
      if(!b||b.disabled||!active())return;
      const d=b.dataset;
      if(d.srMode)return switchMode(d.srMode);
      if(d.srLocate){
        const [x,y]=d.srLocate.split(',').map(Number);
        if(abs(x,map.width)&&abs(y,map.height))locate(x,y);
        return;
      }
      if(d.srRoom!=null||d.srObject!=null||d.srChange!=null)resetProof(true);
      if(d.srRoom!=null)showRoom(rooms[Number(d.srRoom)]);
      else if(d.srObject!=null)showObject(objects[Number(d.srObject)],false);
      else if(d.srChange!=null)showObject(changes[Number(d.srChange)],true);
      else return;
      detail.scrollTop=0;
      for(const entry of list.querySelectorAll('.sr-entry')){
        const hit=['srObject','srRoom','srChange'].some(k=>d[k]!=null&&entry.dataset[k]===d[k]);
        entry.classList.toggle('active',hit);
        entry.setAttribute('aria-pressed',String(hit));
      }
    });
    switchMode(restore?.mode||'rooms');
    if(options.survey&&!restore)el('history').click();
    if(restore){
      const r=rooms.find(row=>row.template_key===restore.key);
      if(!r){note('房间或模板已变化，请重新选择。');return;}
      query.value=restore.query;filter.value=restore.filter;fill();
      const entry=mode==='rooms'&&list.querySelector('[data-sr-room="'+r.index+'"]');
      if(entry)entry.click();else showRoom(r);
      list.scrollTop=restore.scroll;
    }
  };
})();
