// The only operations are read-only review and an isolated restore exercise.
// The optional pair is published separately. No live restore token or path is accepted.
(() => {
  'use strict';
  function validRoster(data) {
    if(data?.ok===false)return typeof data.error==='string'&&!!data.error;
    const count=n=>Number.isInteger(n)&&n>=0&&n<=4096;
    if(data?.ok!==true||![data.before,data.after,data.matched,data.old_only,data.new_only,data.conflicts].every(count)||
       data.matched+data.old_only+data.conflicts!==data.before||data.matched+data.new_only+data.conflicts!==data.after||
       !Array.isArray(data.changes)||data.changes.length>20000)return false;
    const identities=new Set(),people=new Map(),seen=new Set();
    const text=v=>typeof v==='string'&&v.length>0;
    const identity=v=>v===null||(text(v?.name)&&typeof v.female==='boolean'&&count(v.index)&&v.index<4096&&typeof v.custom==='string');
    const skill=v=>v===null||(Number.isFinite(v)&&v>=0&&v<=1000000);
    const gear=v=>v===null||(text(v?.id)&&text(v.title));
    const slots=['helmet','boots','armor','pick','axe','weapon','item_1','item_2'];
    let old=0,added=0,conflicts=0;
    for(const row of data.changes){
      if(!row||!Number.isInteger(row.serial)||row.serial<=0||row.serial>=0xffffffff)return false;
      const {serial,kind,key,name,label,before:a,after:b}=row;
      if(identities.has(serial)||a===b)return false;
      if(kind==='identity'){
        if(people.has(serial)||!identity(a)||!identity(b))return false;
        if(a===null)added++;
        else if(b===null)old++;
        else if(a.index===b.index&&a.female===b.female&&a.custom===b.custom)return false;
        else conflicts++;
        identities.add(serial);
        continue;
      }
      if(!text(key)||!text(name)||!text(label)||(people.has(serial)&&people.get(serial)!==name))return false;
      people.set(serial,name);
      const k=JSON.stringify([serial,kind,key]);
      if(seen.has(k))return false;
      seen.add(k);
      if(kind==='skill'){if(!skill(a)||!skill(b))return false;}
      else if(kind==='equipment'){if(!slots.includes(key)||!gear(a)||!gear(b)||a?.id===b?.id)return false;}
      else if(kind==='carried'){if(![a,b].every(n=>count(n)&&n<=256))return false;}
      else return false;
    }
    return old===data.old_only&&added===data.new_only&&conflicts===data.conflicts&&people.size<=data.matched;
  }
  function residentValues(row,first,last){
    const {serial,name,kind,key,label,before,after}=row;
    const identity=v=>v?`${v.name} · ${v.female?'女':'男'} · 姓名编号 ${v.index}${v.custom?'（自定义）':''}`:'无此记录';
    const types={skill:'技能',equipment:'装备',carried:'随身物品'};
    const value=v=>kind==='identity'?identity(v):kind==='equipment'?
      (v?v.title+(v.id===v.title?'':' · '+v.id):'空槽'):kind==='carried'?v+' 件':v===null?'无此技能':String(v);
    const person=kind==='identity'?'#'+serial:name+' · #'+serial;
    const item=kind==='identity'?(before&&after?'资料不同，未逐项比较':before?'仅'+first:'仅'+last):types[kind]+' · '+label;
    return [person,item,value(before),value(after)];
  }
  window.CTWRosterDelta=Object.freeze({valid:validRoster,values:residentValues});
  function presentRoster(data,query,escape,first,last) {
    const header=['居民','项目',first,last];
    const summary=`居民 ${data.before} → ${data.after} 人 · 资料相符 ${data.matched} 人 · 仅前者 ${data.old_only} 人 · 仅后者 ${data.new_only} 人 · 同号资料不同 ${data.conflicts} 人。只对照技能、装备和随身物品。`;
    const exact=/^#\d+$/.test(query);
    const rows=[];
    for(const row of data.changes){
      const {serial,key}=row;
      const [person,item,a,b]=residentValues(row,first,last);
      if(query&&(exact?'#'+serial!==query:![person,item,key,a,b].join(' ').toLowerCase().includes(query)))continue;
      rows.push([person,item,a,b]);
    }
    const format=([person,item,a,b])=>[escape(person),escape(item),escape(a),'<strong>'+escape(b)+'</strong>'];
    return {header,summary,rows,format};
  }
  const retainedValid=v=>v?.ok===true&&v.read_only===true&&v.retained===true&&v.format==='ctw-snapshot-pair/1'&&
    v.rehearsal_only===true&&v.loaded_in_game===false&&/^[a-f0-9]{64}$/.test(v.revision)&&
    /^slot\d+$/i.test(v.slot)&&/^[a-zA-Z0-9_-]+$/.test(v.snapshot_id)&&typeof v.origin_known==='boolean'&&
    [v.restored,v.returned].every(n=>Number.isSafeInteger(n)&&n>0)&&Number.isSafeInteger(v.bytes)&&v.bytes>=0;
  window.CTWSnapshotReview=({args,label,dialog,escape,integer,invoke,isCurrent,onVerified,archive=null})=>{
    const retained=!!archive;
    const beforeLabel=retained?'恢复副本':'快照',afterLabel=retained?'回退副本':'当前存档';
    const {snapshot_id,profile,slot}=args;
    const basicNames={...window.CTWSaveBasics.labels,day:'天数',maximum:'法力上限',max_hp:'生命上限'};
    const tabs={files:'文件',basics:'基础',grid:'方块',terrain:'水位与探索',inventory:'库存',tech:'科技',residents:'居民',quests:'任务',objects:'对象',fields:'事件',rooms:'结构'};
    const fileState={same:'一致',changed:'内容不同',snapshot_only:retained?'仅恢复':'仅快照',current_only:retained?'仅回退':'仅当前'};
    const chunk=80;
    dialog(retained?'槽位副本复核':'快照对照',`<section id="snapshot-review">
      <div class="sr-row"><strong>${escape(label)}</strong><span class="help">${escape(snapshot_id)} · ${beforeLabel} → ${afterLabel}</span>
      <select id="sr-world" aria-label="选择两边都有的地图文件" disabled></select></div>
      <div id="sr-source"></div>
      <div class="sr-row"><div class="segmented">${Object.entries(tabs).map(([k,n])=>`<button data-sr="${k}" disabled>${n}</button>`).join('')}</div>
        <input type="search" id="sr-query" placeholder="筛选名称、编号或坐标" aria-label="筛选差异" disabled></div>
      <div id="sr-summary">正在核对快照和存档文件…</div>
      <div id="sr-scroll"><table class="v2-table"><thead></thead><tbody></tbody></table></div>
      <div class="sr-row sr-pagination"><span id="sr-count"></span><button class="btn" id="sr-back" disabled>上一页</button><button class="btn" id="sr-next" disabled>下一页</button></div>
      <div class="sr-row sr-actions"><div id="sr-message" role="status">仅在临时目录演练恢复和回退，不替换原文件。</div>
        <button class="btn" id="sr-refresh" disabled>重新对照</button>
        ${retained?'':'<label class="sr-retain" title="在 save_projects 目录保留恢复后与回退后的两份槽位，不更改原档"><input id="sr-retain" type="checkbox" disabled>保留两份副本</label><button class="btn soft" id="sr-rehearse" disabled>演练恢复与回退</button>'}</div>
    </section>`);
    const host=document.getElementById('snapshot-review');
    const el=k=>host.querySelector('#sr-'+k);
    const buttons=[...host.querySelectorAll('[data-sr]')];
    const current=()=>host.isConnected && isCurrent();
    const fieldNote=d=>d.unresolved?' · 另有 '+d.unresolved+' 项同类型数据未解析，无法核对值':'';
    let result=null,tab='files',offset=0,working=false;
    const message=(text,tone='')=>{el('message').textContent=text; el('message').dataset.tone=tone;};
    const total=k=>{
      if (!result) return '—';
      if (k==='files') return result.files.length;
      const detail=k==='terrain'?result.detail?.grid?.environment:result.detail?.[k];
      if (k==='terrain') return detail?integer(detail.cells.length):'—';
      return detail?.ok?integer((k==='grid'?detail.cells:k==='objects'||k==='rooms'?detail.rows:detail.changes).length):'—';
    };
    function controls() {
      el('world').disabled=working || !result || result.maps.length<2;
      if(!retained)el('retain').disabled=el('rehearse').disabled=working || !result?.can_rehearse;
      el('refresh').disabled=working;
      el('query').disabled=working || !result;
      for (const b of buttons) {
        const key=b.dataset.sr;
        b.disabled=working || !result || (key!=='files' && !result.file) ||
          (key==='terrain' && !result?.detail?.grid?.environment)||(key==='basics'&&!result.detail?.basics);
        b.textContent=tabs[key]+' '+total(key);
        b.classList.toggle('active',key===tab);
        b.setAttribute('aria-pressed',String(key===tab));
      }
    }
    const fileInfo=(hash,size)=>hash?`<span class="sr-file" title="SHA-256 ${escape(hash)}">${integer(size)} 字节 · ${escape(hash.slice(0,12))}…</span>`:'—';
    const value=(v,tech)=>!v?'无此条目':!tech?integer(v[0]):(['锁定','可研究','已完成'][v[0]]+' · '+Number((v[1]*100).toFixed(4))+'%');
    const changed=(a,b)=>a!==b?`<strong>${escape(b)}</strong>`:escape(b);
    function paint(){
      controls();
      const d=result?.detail?.[tab];
      const q=el('query').value.trim().toLowerCase();
      let header=[],rows=[],summary='',format;
      if (!result) return;
      if (tab==='files'){
        header=['文件',beforeLabel,afterLabel,'结果'];
        summary=result.same?'清单内所有文件的内容逐字节一致。':'文件内容有差异。其余标签仅核对所选地图中能解析的字段。';
        rows=result.files.filter(f=>!q || (f.name+' '+fileState[f.state]+' '+f.before+' '+f.after).toLowerCase().includes(q));
        format=f=>[escape(f.name),fileInfo(f.before,f.before_size),fileInfo(f.after,f.after_size),fileState[f.state]];
      } else if (tab==='terrain'){
        const grid=result.detail.grid, env=grid.environment;
        header=retained?['坐标','恢复水位','回退水位','恢复探索','回退探索']:['坐标','快照水位','当前水位','快照探索','当前探索'];
        const water=v=>v===0?'0（无标记）':v===128?'0（有标记）':String(v&31);
        const fog=v=>v?'已探索':'未探索';
        const pos=i=>`(${i%grid.width}, ${Math.floor(i/grid.width)})`;
        summary=`变化 ${integer(env.cells.length)} 格　水位 ${integer(env.water)} · 探索 ${integer(env.explored)}。仅比较保存到磁盘的数据。`;
        format=([i,a,b,x,y])=>[pos(i),water(a),changed(water(a),water(x)),fog(b),changed(fog(b),fog(y))];
        rows=q?env.cells.filter(([i,a,b,x,y])=>[pos(i),water(a),water(x),fog(b),fog(y)].some(v=>
          v.replaceAll(' ','').includes(q.replaceAll(' ','')))):env.cells;
      } else if (!d?.ok) {
        summary=d?.error||'两边没有可以比较的同名地图文件';
      } else if(tab==='basics'){
        header=['范围','字段',beforeLabel,afterLabel];
        summary=`已核对 ${d.checked} 项 · ${d.changes.length} 项变化 · 对应居民 ${d.matched} 人`+
          (d.unmatched===null?' · 居民表无法核对':d.unmatched?' · 两边另有 '+d.unmatched+' 条资料不匹配':'')+
          (d.unknown?' · '+d.unknown+' 项缺读数':'')+'。坐标按像素比较，天数与时刻分开。';
        const fields=r=>[r.serial?r.name+' #'+r.serial:'世界',basicNames[r.field],...[r.before,r.after].map(v=>window.CTWSaveBasics.display(r.field,v))];
        rows=d.changes.filter(r=>!q||(q.startsWith('#')?'#'+r.serial===q:fields(r).join(' ').toLowerCase().includes(q)));
        format=r=>{const [who,label,a,b]=fields(r);return [escape(who),escape(label),escape(a),changed(a,b)];};
      } else if(tab==='residents'){
        ({header,summary,rows,format}=presentRoster(d,q,escape,beforeLabel,afterLabel));
      } else if(tab==='objects'){
        const {coord,codes,markerNote}=window.CTWObjectDelta;
        header=['对象','坐标',beforeLabel,afterLabel];
        summary=`对象 ${d.before_count} → ${d.after_count} · 按位置增加 ${d.added}、减少 ${d.removed}、原位换号 ${d.renumbered}、同号标记变化 ${d.marker_changes||0}。登记 ${d.before_rooms} → ${d.after_rooms}${d.rooms_changed?'（有变化）':''}。序号不能确认实例身份。`;
        const find=q.replaceAll('，',',').replace(/\s/g,'');
        rows=d.rows.filter(r=>!find||[r.id,r.name,coord(r),coord(r)+(r.moving?' · 移动对象':'')+(r.on_map?'':' · 图外'),codes(r.before),codes(r.after),markerNote(r)].some(label=>label.toLowerCase().replace(/\s/g,'').includes(find)));
        format=r=>[escape(r.name)+'<br><small>'+escape(r.id)+'</small>',coord(r)+(r.moving?' · 移动对象':'')+(r.on_map?'':' · 图外'),
           escape(codes(r.before)),changed(codes(r.before),codes(r.after))+(markerNote(r)?'<br><strong>'+escape(markerNote(r))+'</strong>':'')];
      } else if(tab==='rooms'){
        header=['模板与起点　·　'+beforeLabel+' → '+afterLabel+'　·　展开查看图层和固定对象'];
        ({summary,rows,format}=window.CTWRoomDelta.present(d,q,escape,result.detail.grid));
      } else if(tab==='fields'){
        const {title,typed}=window.CTWFieldDelta;
        header=['世界事件','字段名',beforeLabel,afterLabel];
        summary=`世界事件 ${d.before} → ${d.after} 项 · ${d.changes.length} 项变化`+fieldNote(d)+'。按存档记录核对，不推断事件结果。';
        rows=d.changes.filter(r=>[title(r.key),r.key,typed(r.before),typed(r.after)].join(' ').toLowerCase().includes(q));
        format=r=>[escape(title(r.key)),escape(r.key),escape(typed(r.before)),changed(typed(r.before),typed(r.after))];
      } else if(tab==='quests'){
        const describe=window.CTWQuestStateText;
        header=['任务 ID',beforeLabel,afterLabel];
        summary=`任务栏 ${d.before} → ${d.after} 条 · ${d.changes.length} 项记录变化。任务消失不能证明完成或领取奖励。`;
        rows=d.changes.filter(r=>[r.id,describe(r.before),describe(r.after)].join(' ').toLowerCase().includes(q));
        format=r=>[escape(r.id),escape(describe(r.before)),changed(describe(r.before),describe(r.after))];
      } else if (tab==='grid'){
        const title=id=>d.names[id].title;
        const search=d.names.map(n=>(n.id+' '+n.title).toLowerCase().includes(q));
        const pos=i=>`(${i%d.width}, ${Math.floor(i/d.width)})`;
        header=retained?['坐标','恢复前景','回退前景','恢复内层','回退内层']:['坐标','快照前景','当前前景','快照内层','当前内层'];
        summary=`${d.width} × ${d.height}　变化 ${integer(d.cells.length)} 格　前景 ${integer(d.front)} · 内层 ${integer(d.inner)}。按材质名核对，不推断结构归属。`;
        rows=q?d.cells.filter(([i,a,b,x,y])=>search[a]||search[b]||search[x]||search[y]||pos(i).replaceAll(' ','').includes(q.replaceAll(' ',''))):d.cells;
        const material=(id,other)=>`<span title="${escape(d.names[id].id)}">${other!==undefined && other!==id?
          '<strong>'+escape(title(id))+'</strong>':escape(title(id))}</span>`;
        format=([i,a,b,x,y])=>[pos(i),material(a),material(x,a),material(b),material(y,b)];
      } else {
        header=['名称','内部编号',beforeLabel,afterLabel];
        summary=`${tabs[tab]} ${integer(d.before)} → ${integer(d.after)} 条　${integer(d.changes.length)} 项变化。缺少条目与零值分开显示。`;
        rows=q?d.changes.filter(r=>(r.title+' '+r.id).toLowerCase().includes(q)):d.changes;
        format=r=>[escape(r.title),escape(r.id),escape(value(r.before,tab==='tech')),changed(value(r.before,tab==='tech'),value(r.after,tab==='tech'))];
      }
      el('summary').textContent=summary;
      offset=Math.max(0,Math.min(offset,Math.floor(Math.max(0,rows.length-1)/chunk)*chunk));
      const end=Math.min(offset+chunk,rows.length);
      const shown=rows.slice(offset,end);
      host.querySelector('thead').innerHTML=header.length?'<tr>'+header.map(n=>'<th>'+n+'</th>').join('')+'</tr>':'';
      host.querySelector('tbody').innerHTML=shown.map(r=>'<tr>'+format(r).map(s=>'<td>'+s+'</td>').join('')+'</tr>').join('') ||
        (header.length?`<tr><td colspan="${header.length}">${q?'没有匹配的记录':tab==='rooms'?'两份存档都没有可逐层核对的结构模板':tab==='fields'&&d?.unresolved?'可核对的字段没有差异':'这些字段没有差异'}</td></tr>`:'');
      el('scroll').scrollTop=0;
      el('back').disabled=working || !offset;
      el('next').disabled=working || end===rows.length;
      el('count').textContent=rows.length?`${integer(offset+1)} – ${integer(end)} / ${integer(rows.length)} 条`:'';
    }
    function verify(v) {
      if (!v?.ok) throw Error(v?.error||'无法读取存档对照');
      if (v.read_only!==true || v.slot!==slot || v.profile!==profile || v.snapshot_id!==snapshot_id ||
          !/^[0-9a-f]{64}$/i.test(v.revision)) throw Error('返回的快照来源与所选槽位不一致');
    }
    function validate(v,file){
      verify(v);
      const validFile=f=>/^game\d+\.sav$/i.test(f);
      const invalid=()=>{throw Error('对照文件的名称、摘要或状态不一致');};
      if (v.verified!==true || typeof v.origin_known!=='boolean'||!Array.isArray(v.files) || !v.files.length ||
        !Array.isArray(v.maps)||(file&&file!==v.file))invalid();
      const seen=new Set(),common=[];
      let oldMap=false,newMap=false;
      for(const item of v.files){
        const {name,before,after,before_size:a,after_size:b,state}=item||{};
        if(typeof name!=='string'||!/^(?:info|game\d+\.sav)(?:\.bak)?$/i.test(name)||seen.has(name.toLowerCase()))invalid();
        seen.add(name.toLowerCase());
        for(const [hash,n] of [[before,a],[after,b]]){
          if(hash===null?n!==null:typeof hash!=='string'||!/^[0-9a-f]{64}$/.test(hash)||!Number.isSafeInteger(n)||n<0)invalid();
        }
        if((!before&&!after)||(before===after&&a!==b)||
            state!==(!before?'current_only':!after?'snapshot_only':before===after?'same':'changed'))invalid();
        if(validFile(name)){
          oldMap ||= !!before;newMap ||= !!after;
          if(before&&after)common.push(name);
        }
      }
      if(JSON.stringify(v.maps)!==JSON.stringify(common)||v.can_rehearse!==(!retained&&oldMap&&newMap)||
        v.same!==v.files.every(f=>f.state==='same')||v.file!==(file||common[0]||null))invalid();
      if(retained&&(!retainedValid(v)||v.revision!==archive.revision||v.origin_known!==archive.origin_known||
         v.restored!==archive.restored||v.returned!==archive.returned||v.bytes!==archive.bytes||
         v.restored!==v.files.filter(f=>f.before).length||v.returned!==v.files.filter(f=>f.after).length||
         v.bytes!==v.files.reduce((n,f)=>n+(f.before_size||0)+(f.after_size||0),0)))invalid();
      if (!v.file) {if(v.detail!==null)invalid();return;}
      const {grid,inventory,tech}=v.detail||{};
      const d=v.detail?.basics;
      if(d?.ok){
        const fields=new Set();
        if(![d.matched,d.unknown,d.checked,d.unmatched??0].every(n=>Number.isSafeInteger(n)&&n>=0)||
           d.checked+d.unknown!==12+5*d.matched||!Array.isArray(d.changes)||d.changes.length>d.checked||
           d.changes.some(row=>{
             if(!row||!Number.isSafeInteger(row.serial)||row.serial<0||typeof row.name!=='string'||
               !Object.hasOwn(basicNames,row.field)||(!row.serial)!==['gold','mana','maximum','time','day','level','xp','additional_dwarfs','production','hardening','magic','education'].includes(row.field)||
               ![row.before,row.after].every(Number.isFinite)||row.before===row.after)return true;
             const key=row.serial+'/'+row.field;
             if(fields.has(key))return true;fields.add(key);return false;
           }))throw Error('基础字段、居民序号或对照计数不符');
      }
      for (const part of [inventory,tech]) {
        if (!part || (part.ok && !Array.isArray(part.changes))) throw Error('库存或科技对照不完整');
      }
      if (v.detail?.quests?.ok && !Array.isArray(v.detail.quests.changes)) throw new Error('任务对照不完整');
      if (v.detail.residents!==undefined&&!validRoster(v.detail.residents)) throw new Error('居民人数、身份或变更内容不一致');
      if (!window.CTWFieldDelta.valid(v.detail.fields)) throw Error('世界事件的记录、类型或计数不一致');
      if (!grid) throw Error('缺少地图对照');
      if(v.detail.objects && !window.CTWObjectDelta.valid(v.detail.objects,grid.width,grid.height))
        throw Error('对象变化数量或位置不一致');
      if (!window.CTWRoomDelta.valid(v.detail.rooms,grid,v.detail.objects))
        throw Error('结构与所选文件的图层、对象或登记记录不一致');
      if (grid.ok) {
        let last=-1, front=0, inner=0;
        if (!Array.isArray(grid.cells) || !Array.isArray(grid.names) || ![grid.width,grid.height].every(n=>Number.isInteger(n)&&n>0&&n<=1000))
          throw Error('地图对照尺寸无效');
        for(const cell of grid.cells) {
          const [i,a,b,x,y]=cell;
          if (cell.length!==5 || !Number.isInteger(i) || i<=last || i>=grid.width*grid.height ||
              ![a,b,x,y].every(n=>Number.isInteger(n) && grid.names[n]) || (a===x && b===y)) throw Error('地图变化格无效');
          last=i;
          front+=Number(a!==x); inner+=Number(b!==y);
        }
        if (grid.front!==front || grid.inner!==inner) throw Error('地图差异计数不一致');
        const env=grid.environment;
        if (env) {
          let water=0,fog=0,prev=-1;
          for(const row of env.cells) {
            const [i,a,b,x,y]=row;
            if (row.length!==5 || !Number.isInteger(i) || i<=prev || i>=grid.width*grid.height ||
                ![a,x].every(v=>[0,128,129,131,135,143,159].includes(v)) ||
                ![b,y].every(v=>v===0 || v===1) || (a===x && b===y)) throw Error('水位或探索差异无效');
            prev=i;water+=Number(a!==x);fog+=Number(b!==y);
          }
          if (water!==env.water || fog!==env.explored) throw Error('水位或探索差异计数不一致');
        }
      }
    }
    async function load(file=null){
      if (!current() || working) return;
      working=true;
      result=null;
      controls();
      el('source').textContent=profile||'';
      if(!retained)el('retain').checked=false;
      el('count').textContent='';
      el('summary').textContent='正在核对快照和存档文件…';
      el('back').disabled=el('next').disabled=true;
      host.querySelector('thead').innerHTML=host.querySelector('tbody').innerHTML='';
      message(retained?'仅比较保存时的两份文件。未读取当前槽位，未测试游戏加载。':'仅在临时目录演练恢复和回退，不替换原文件。');
      try{
        const response=retained?await invoke('review_retained_snapshot',{revision:archive.revision,file}):await invoke('compare_save_snapshot',{...args,file});
        if (!current()) return;
        validate(response,file);
        result=response;
        if(!retained)onVerified(response);
        if (!result.file || (tab==='terrain' && !result.detail.grid.environment)) tab='files';
        el('world').innerHTML=result.maps.map(n=>`<option>${escape(n)}</option>`).join('')||'<option>无同名地图</option>';
        if (result.file) el('world').value=result.file;
        el('source').textContent=retained?
          (result.origin_known?'导出时已核对来源':'旧快照未记录来源，无法确认同一世界')+' · 恢复 '+result.restored+' 个文件 · 回退 '+result.returned+' 个文件':
          (result.origin_known?'已核对快照来源 · ':'旧快照未记录来源，请确认是否为同一世界 · ')+profile;
        el('source').dataset.known=String(result.origin_known);
        el('query').value='';offset=0;
      } catch(e) {
        if (!current()) return;
        result=null;
        el('summary').textContent='未完成对照';
        message(String(e?.message||e),'error');
      } finally {
        if (current()) { working=false;paint(); }
      }
    }
    async function rehearse(){
      if (!result?.can_rehearse || working || !current()) return;
      const {revision,files}=result,retain=el('retain').checked;
      working=true;paint();
      message('正在临时目录恢复、逐文件校验并回退…');
      try{
        const r=await invoke('rehearse_save_snapshot',{...args,revision,retain});
        if (!current()) return;
        verify(r);
        if (r.rehearsal_only!==true || r.revision!==revision || r.restored!==files.filter(f=>!!f.before).length ||
            r.returned!==files.filter(f=>!!f.after).length) throw Error('演练结果与预览文件数不一致');
        if(retain){
          const a=r.archive;
          if(!retainedValid(a)||a.slot!==slot||a.snapshot_id!==snapshot_id||a.origin_known!==result.origin_known||
            a.restored!==r.restored||a.returned!==r.returned||typeof a.path!=='string'||!a.path||
            a.bytes!==files.reduce((sum,v)=>sum+(v.before_size||0)+(v.after_size||0),0))throw Error('保存的两份副本与所选槽位不一致');
          el('retain').checked=false;
          message('已核对恢复 '+a.restored+' 个文件、回退 '+a.returned+' 个文件。未测试游戏加载。'+a.path,'success');
        }else{
          if(r.archive)throw Error('返回了未请求的槽位副本。');
          message(`临时副本恢复 ${r.restored} 个文件，回退 ${r.returned} 个文件，均逐字节一致。未测试游戏加载。`,'success');
        }
      }catch(e){
        if (!current()) return;
        result.can_rehearse=false;
        message(String(e?.message||e)+'。请重新对照。','error');
      }finally{
        if (current()){working=false;paint();}
      }
    }
    for(const b of buttons) b.onclick=()=>{
      tab=b.dataset.sr;
      el('query').value='';offset=0;paint();
    };
    el('query').oninput=()=>{offset=0;paint();};
    el('back').onclick=()=>{offset-=chunk;paint();};
    el('next').onclick=()=>{offset+=chunk;paint();};
    el('world').onchange=()=>load(el('world').value);
    el('refresh').onclick=()=>load(result?.file||null);
    if(!retained){
      el('rehearse').onclick=rehearse;
      el('retain').onchange=()=>message(el('retain').checked?'演练成功后将两份完整槽位另存到 save_projects。':'临时副本在演练后删除。');
    }
    load();
  };
  window.CTWSnapshotReview.validArchive=retainedValid;
})();
