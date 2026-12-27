// A map captured before a room appears is independent of the existing
// "follow a room" observation. The archive viewer never scans the game.
(() => {
  'use strict';
  const hash=s=>typeof s==='string' && /^[a-f0-9]{64}$/.test(s);
  const number=v=>Number.isSafeInteger(v)&&v>=0;
  const validInfo=info=>info && hash(info.sha256) && number(info.captured_ms) &&
    number(info.width) && number(info.height) && info.width>0 && info.height>0 &&
    info.width<=1000 && info.height<=1000 && info.width*info.height<=200000 &&
    number(info.layers) && info.layers<=info.width*info.height*2 && number(info.objects);
  const valid=r=>r?.ok===true && r.read_only===true && r.can_delete===false;
  const current=(r,scan)=>r.pid===scan.pid && r.signature===scan.signature &&
    r.info?.width===scan.map_width && r.info?.height===scan.map_height && !!r.token;
  const anchorKey=o=>JSON.stringify([o.id,o.col,o.row]);
  function validAnchors(c,a){
    const inside=o=>o&&typeof o.id==='string'&&o.id.length>0&&o.id.length<=128&&
      number(o.col)&&o.col>=a.left&&o.col<=a.right&&number(o.row)&&o.row>=a.top&&o.row<=a.bottom;
    const all=[...c.matched_objects,...c.added_objects,...c.duplicate_objects];
    if(!all.every(inside)||new Set(all.map(anchorKey)).size!==all.length)return false;
    const added=new Set(c.added_objects.map(anchorKey));
    return c.shared_objects.every(o=>inside(o)&&added.delete(anchorKey(o)));
  }
  function validPair(r){
    if(!valid(r) || !hash(r.revision) || r.generation!==true || r.same_world_confirmed!==false ||
      !validInfo(r.before)|| !validInfo(r.info)||r.before.width!==r.info.width ||
      r.before.height!==r.info.height || r.before.captured_ms>r.info.captured_ms)return false;
    const {info,changes:c}=r, a=info.area;
    if(!a||![a.left,a.top,a.right,a.bottom].every(number)||a.right>=info.width||a.bottom>=info.height)return false;
    const w=a.right-a.left+1,h=a.bottom-a.top+1;
    if(!c||w<1||h<1||w>400||h>400||c.replay?.roundtrip!==true||c.replay.added_layers!==c.added||
      c.replay.added_objects!==c.added_objects?.length ||
      ![c.grid,c.layers,c.matched_objects,c.added_objects,c.duplicate_objects,c.shared_objects,c.other].every(Array.isArray)||
      c.grid.length!==h||!c.grid.every(line=>typeof line==='string'&&line.length===w&&/^[0-9a-f]+$/.test(line))||
      c.added_objects.length+c.matched_objects.length+c.duplicate_objects.length!==info.objects||!validAnchors(c,a)||
      ![c.unchanged,c.replaced,c.added,c.other_count,c.distant_count,c.distant_populated,c.replay.remaining_layers,
        c.replay.remaining_objects].every(number)||
      c.layers.length!==info.layers||info.layers<1||!c.before_materials||!c.after_materials)return false;
    const seen=new Set(),counts=[0,0,0,0];
    for(const row of c.layers){
      if(!Array.isArray(row)||row.length!==4)return false;
      const [i,layer,old,next]=row,index=i*2+layer;
      if(!number(i)||i>=w*h||![0,1].includes(layer)||seen.has(index)||!number(next)||
        (old!==null&&(!number(old)||old>=65535||typeof c.before_materials[old]!=='string'||!c.before_materials[old]))||
        next>=65535||typeof c.after_materials[next]!=='string'||!c.after_materials[next])return false;
      const v=(parseInt(c.grid[Math.floor(i/w)][i%w],16)>>(layer*2))&3;
      const state=old===null?2:c.before_materials[old].toLowerCase()===c.after_materials[next].toLowerCase()?1:3;
      if(v!==state)return false;
      seen.add(index);
    }
    let cells=0;
    for(const line of c.grid)for(const digit of line){
      const v=parseInt(digit,16);counts[v&3]++;counts[v>>2]++;if(v)cells++;
    }
    return cells===info.cells&&counts[1]===c.unchanged&&counts[2]===c.added&&counts[3]===c.replaced&&
      c.added+c.unchanged+c.replaced===info.layers;
  }
  const time=n=>new Date(n).toLocaleString();
  const describe=b=>time(b.captured_ms)+' · '+b.width+' × '+b.height+' · '+b.layers+' 层 · '+b.objects+' 个锚点';
  const message=e=>String(e?.message||e);
  window.CTWRoomGeneration=({invoke,dialog,showPair,backToScan,isCurrent,escape,objectLabel})=>{
    const archives=new WeakMap();
    let last=null;
    async function capture(scan,active){
      const {pid,signature}=scan;
      const r=await invoke('export_world_baseline',{pid,signature});
      if(!active())return '';
      if(!r?.ok)throw Error(r?.error||'全图基准保存失败');
      if(!valid(r)||!r.path||!validInfo(r.info)||!current(r,scan))throw Error('保存结果与扫描地图不符，请重新扫描。');
      last={info:r.info,token:r.token};
      return '已保存全图基准 · '+r.info.layers+' 层 · '+r.info.objects+' 个锚点 · '+r.path;
    }
    function choose(scan,index){
      const key=scan.structures[index]?.review_key;
      if(!hash(key)||!isCurrent(scan))return;
      const source=last;
      dialog('核对新生成的结构',`<section id="room-source">
        <p>选择结构出现前的全图基准，逐层对照当前选中的房间。已有的房间基准也可作为全图使用。</p>
        <div class="room-origin" role="status"></div>
        <div class="room-actions"><button class="btn" data-room-return>返回</button>
          <span class="spacer"></span><button class="btn soft" data-world-file>选择基准文件…</button>
          <input type="file" data-world-input accept=".json,application/json" hidden>
          <button class="btn primary" data-world-last hidden>使用上次全图</button>
        </div><div class="help" data-world-note></div></section>`);
      const host=document.getElementById('room-source'),q=s=>host.querySelector(s);
      const prior=q('[data-world-last]'),open=q('[data-world-file]'),field=q('[data-world-input]'),note=q('[data-world-note]');
      const fits=source&&source.info.width===scan.map_width&&source.info.height===scan.map_height;
      prior.hidden=!fits;
      q('.room-origin').textContent=source?'上次全图 · '+describe(source.info)+(fits?'':' · 尺寸与当前地图不同'):
        '还没有全图基准。可在结构出现前扫描地图，点击“保存全图基准”。';
      q('[data-room-return]').onclick=()=>backToScan(scan,index,host);
      let pending=false;
      async function compare(file){
        if(pending||!host.isConnected)return;
        pending=true;prior.disabled=open.disabled=true;
        note.textContent='正在逐层核对地图和对象…';
        try{
          if(!isCurrent(scan))throw Error('当前地图已变化，请重新扫描。');
          if(file&&file.size>24*1024*1024)throw Error('基准文件超过 24 MB');
          const doc=file?await file.text():null;
          if(!host.isConnected)return;
          if(!isCurrent(scan))throw Error('当前地图已变化，请重新扫描。');
          const r=await invoke('compare_room_generation',{review_key:key,token:file?null:source?.token,document:doc});
          if(!host.isConnected)return;
          if(!r?.ok)throw Error(r?.error||'生成对照失败');
          if(!isCurrent(scan)||!validPair(r)||!current(r,scan)||r.archived!==false||
             r.review_key!==key||(!file&&(source?.token!==r.token||source?.info.sha256!==r.before.sha256)))
            throw Error('地图、结构或全图基准不一致，请重新扫描。');
          last={token:r.token,info:r.before};
          showPair(r,scan,index);
        }catch(e){if(host.isConnected)note.textContent=message(e);}
        finally{pending=false;prior.disabled=open.disabled=false;}
      }
      prior.onclick=()=>{if(fits)compare(null);};
      open.onclick=()=>field.click();
      field.onchange=()=>{const file=field.files?.[0];field.value='';if(file)compare(file);};
    }
    function bindExport(host,r){
      if(r.archived){
        window.CTWRoomFollowUp({invoke,dialog,showPair,escape,objectLabel},host,r,archives.get(r));
        return;
      }
      const button=host.querySelector('[data-room-pair-export]');
      if(!button||r.archived)return;
      const note=host.querySelector('[data-room-pair-note]');
      button.onclick=async()=>{
        if(button.disabled)return;
        button.disabled=true;note.textContent='正在保存两次读数并回放核验…';
        try{
          const v=await invoke('export_room_generation',{revision:r.revision});
          if(!host.isConnected)return;
          if(!v?.ok)throw Error(v?.error||'导出失败');
          if(!valid(v)||v.revision!==r.revision||!v.path)throw Error('导出与核对结果不一致。');
          note.textContent='已回放核验 · '+v.path;
        }catch(e){if(host.isConnected){note.textContent=message(e);button.disabled=false;}}
      };
    }
    window.addEventListener('click',e=>{
      const button=e.target.closest('[data-room-archive]');
      if(!button)return;
      e.preventDefault();e.stopImmediatePropagation();
      const input=document.createElement('input');
      input.type='file';input.accept='.json,application/json';
      input.onchange=async()=>{
        const file=input.files?.[0];
        if(!file||!button.isConnected)return;
        dialog('回放生成对照','<div id="pair-load" role="status">正在重新计算两次读数…</div>');
        const host=document.getElementById('pair-load');
        try{
          if(file.size>48*1024*1024)throw Error('对照文件超过 48 MB');
          const doc=await file.text();
          if(!host.isConnected)return;
          const r=await invoke('read_room_generation',{document:doc});
          if(!host.isConnected)return;
          if(!r?.ok)throw Error(r?.error||'回放失败');
          if(!validPair(r)||r.archived!==true||r.pid!=null||r.signature!=null)throw Error('对照文件内容不一致。');
          archives.set(r,doc);
          showPair(r,null,-1);
        }catch(e){if(host.isConnected)host.textContent=message(e);}
      };
      input.click();
    },true);
    function diskRecords(r,objects,room){
      const {rows,split}=r.records;
      const selected=new Set(split?.selected.map(o=>o.serial));
      const added=r.changes.added_objects.length;
      const changed=rows.filter(t=>t.previous.length===1&&t.current.serial!==t.previous[0]).length;
      const lines=rows.map((t,i)=>{
        const o=objects[room.anchors[i]],prev=t.previous;
        const notes=[window.CTWObjectDelta.markerText[t.marker]];
        if(t.previous_use){
          const p=t.previous_use;
          notes.push('早期同序号为 '+escape(p.id)+' ('+p.col+', '+p.row+')');
        }
        if(t.other_before||t.other_after)notes.push('同格其他固定对象 '+t.other_before+' → '+t.other_after);
        if(t.missing_elsewhere)notes.push('异位同类减少 '+t.missing_elsewhere);
        if(o.rooms.length>1)notes.push('登记范围重叠');
        if(!prev.length){
          if(!r.comparable)notes.push('远处地图无法核对');
          notes.push(selected.has(o.serial)?'已演练取出':'保留记录');
        }
        const state=prev.length>1?'原位重复':!prev.length?'新增':prev[0]===o.serial?'原位同号':'原位换号';
        const prior=prev.length?prev.slice(0,10).map(n=>'#'+n).join('、')+(prev.length>10?' 等 '+prev.length+' 条':''):'无';
        return '<div data-disk-serial="'+o.serial+'"><b>'+escape(o.name)+' ('+o.col+', '+o.row+')</b> · '+state+
          '<br>'+prior+' → #'+o.serial+(notes.length?' · '+notes.join(' · '):'')+'</div>';
      });
      const label='对象序号 · '+rows.length+' 项'+(changed?' · 换号 '+changed:'')+
        (added?' · 新增演练 '+selected.size+' / '+added:'');
      const proof=split?'<p data-disk-proof>只取出 '+selected.size+' 条新增记录，保留 '+split.kept+
        ' 条。按原顺序合回后 '+split.original_bytes.toLocaleString()+' 字节完全一致。</p>':'';
      return '<details class="disk-records"><summary>'+label+'</summary><div>'+proof+lines.join('')+
        '<p class="help">序号仅供本次文件对照，无法确认跨档身份。导出的对照只保留锚点和图层。</p></div></details>';
    }
    // The stored map has its own selection. Never reuse the last live scan
    // or observation token when opening or leaving a disk comparison.
    function showDisk(r,map,room,previous,objects,back){
      if(!r?.ok)throw Error(r?.error||'无法核对所选存档。');
      const {bounds:b,template:t}=room,info=r.info,area=info?.area;
      const cells=t.front_only+t.inner_only+t.both;
      if(!validPair(r)||r.live!==false||r.archived!==false||r.pid!=null||r.token!=null||
        r.signature!=null||r.source_sha256!==map.sha256||r.earlier_sha256!==previous.sha256||
        r.backup!==previous.backup||r.template_key!==room.template_key||
        !number(r.moving_before)||r.moving_before>20000||r.moving_after!==objects.filter(o=>o.moving).length||
        info.captured_ms!==map.modified_ms||r.before.captured_ms!==previous.modified_ms||
        r.before.captured_ms>=info.captured_ms||info.width!==map.width||info.height!==map.height||
        info.cells!==cells||info.layers!==cells+t.both||info.objects!==room.anchors.length||
        area.left!==b.col||area.top!==b.row||area.right!==b.col+b.width-1||area.bottom!==b.row+b.height-1)
        throw Error('存档、房间或文件时间与本次选择不一致，请重新读取。');
      const expected=new Set(room.anchors.map(i=>anchorKey(objects[i])));
      for(const group of ['matched_objects','added_objects','duplicate_objects']){
        for(const anchor of r.changes[group]){
          if(!expected.delete(anchorKey(anchor)))throw Error('对照结果与当前房间的对象类型或坐标不一致。');
        }
      }
      if(expected.size)throw Error('对照结果遗漏了当前房间的匹配对象。');
      for(const [i,l,,id] of r.changes.layers){
        const x=i%b.width,y=Math.floor(i/b.width);
        if(!(Number(t.layers[y][x])&(1<<l))||map.tiles[(b.row+y)*map.width+b.col+x][l]!==id)
          throw Error('对照结果与当前房间的匹配图层不一致。');
      }
      if(r.distant_limit!==Math.floor(r.changes.distant_populated/1000)||
         r.comparable!==(r.changes.distant_populated>0&&r.changes.distant_count<=r.distant_limit))
        throw Error('远处地图核对结果不一致。');
      showPair(r,null,-1,back,diskRecords(r,objects,room));
    }
    return {capture,choose,bindExport,showDisk,validInfo};
  };
})();
