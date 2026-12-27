// The user chooses live or disk explicitly. No fallback between sources.
(() => {
  'use strict';
  const kinds={dig_property:'采集',dig_tunnel:'挖掘隧道',house_activate:'房屋激活',food_to_table:'食物上桌',house_area:'房屋面积',
    deep:'深度',build_block:'建造',put_to_char_inv:'装备',dig_res:'挖掘资源',collect:'收集',find_hidden:'探索',craft:'制作',
    use_device:'使用设施',kill:'击败',technology:'科技研究',shop:'商店',cast_spell:'施法',unknown:'未知条件'};
  const stateName={matched:'任务定义吻合',technology:'科技研究',conflict:'定义冲突',unmapped:'未匹配定义'};
  const summary=row=>{
    if(!row)return '无记录';
    const where=row.listed?(row.position?'任务栏第 '+row.position+' 项':'任务栏内'):'未列入';
    const types=(row.requirements||[]).map(c=>kinds[c.kind]||'未知条件').join('、');
    return [where,types,row.progress].filter(Boolean).join(' · ');
  };
  const awards=row=>{
    const parts=(row.rewards||[]).map(r=>Array.isArray(r)?r[0]+' × '+r[1]:r.name+' × '+r.count);
    const xp=row.experience??row.xp;
    if(xp>0)parts.unshift('经验 '+xp);
    return parts.join(' · ')||'未记录';
  };
  const evidence=r=>{
    const notes=[];
    for(const req of r?.requirements||[]){
      if(req.kind==='technology'&&Array.isArray(req.research)&&req.research.length===2&&req.research.every(Number.isSafeInteger)){
        notes.push(`任务记录 · 第 ${req.research[1]+1} 列，序号 ${req.research[0]}`);
      }
      if(req.kind==='kill'&&Array.isArray(req.targets)&&req.targets.length&&req.targets.every(Number.isSafeInteger)){
        const codes=req.targets.slice(0,16).join('、')+(req.targets.length>16?'…':'');
        notes.push('击败目标编号 · '+codes+'（仅本任务条件）');
      }
      const t=req.tunnel;
      if(req.kind==='dig_tunnel'&&t&&Array.isArray(t.first_points)&&t.first_points.every(p=>Array.isArray(p)&&p.length===2&&p.every(Number.isSafeInteger))){
        notes.push(`隧道坐标 · 去重 ${t.unique} 个，横向最长 ${t.horizontal} 格，纵向最长 ${t.vertical} 格`);
        if(t.first_points.length)notes.push(t.first_points.map(p=>'('+p.join(', ')+')').join('　')+(t.first_points.length<t.unique?' …':''));
        if(t.digest)notes.push('坐标记录 '+t.digest.slice(0,12));
      }
    }
    return notes;
  };
  const progressNote=r=>{
    const info=r?.research;
    if(r?.source!=='technology'||!info)return '';
    if(info.status==='matched'&&info.id===r.tech&&Number.isInteger(info.state)&&Number.isFinite(info.progress)&&
        (info.state===0?info.progress===0:info.state===1?info.progress>=0&&info.progress<1:info.state===2&&info.progress===1)){
      return '科技表 · '+['锁定','可研究','已完成'][info.state]+' '+Number((info.progress*100).toFixed(3))+'%';
    }
    const reason=({unknown:'缺少有效序号',unavailable:'科技表不可用',missing:'未找到该位置',
      invalid:'科技状态与进度不一致',mismatch:'序号指向其他科技'})[info.status]||'记录不完整';
    return '研究待核对 · '+reason;
  };
  const library=['library_craft','library_healt','library_mana','library_skill'];
  function validAlignment(r,keys){
    const info=r.research,p=info?.alignment;
    if(p===undefined)return true;
    const k=r.requirements?.[0]?.research,n=info.named_position;
    const pair=(v,a,b)=>Array.isArray(v)&&v.length===2&&v[0]===a&&v[1]===b;
    return p&&r.requirements.length===1&&r.requirements[0].kind==='technology'&&
      Array.isArray(k)&&k.length===2&&Number.isInteger(k[0])&&k[0]>=0&&k[0]<511&&
      Number.isInteger(k[1])&&k[1]>=0&&k[1]<4&&p.library===library[k[1]]&&
      info.status==='mismatch'&&typeof info.other==='string'&&info.other!==r.tech&&
      !('progress' in info)&&!('state' in info)&&!('progress' in p)&&
      typeof p.source==='string'&&p.source.endsWith('techtree.csv')&&p.id===r.tech&&
      pair(p.csv,...k)&&pair(p.slot,k[0]+1,k[1])&&pair(n,...p.slot)&&
      [0,1,2].includes(p.named_state)&&Number.isSafeInteger(p.ordinary_nodes)&&p.ordinary_nodes>0&&p.ordinary_nodes<=2044&&
      p.task_count===keys.filter(t=>t.tech.toLowerCase()===r.tech.toLowerCase()).length;
  }
  function definitionNotes(row){
    const source=row?.definition;
    if(row?.source!=='matched'||!Array.isArray(source?.targets)||!source.targets.length)return [];
    const labels={creatures:'生物',resources:'物品',block:'方块',prop:'属性',class:'类别',device:'设施'};
    const lines=[];
    for(const t of source.targets){
      if(!t||!Number.isInteger(t.index)||t.index<0||t.kind!==row.requirements[t.index]?.kind||
         !Object.hasOwn(labels,t.field)||!Array.isArray(t.items)||!t.items.length||t.items.length>128||
         !t.items.every(i=>typeof i?.id==='string'&&i.id&&typeof i.title==='string'))continue;
      const names=t.items.map(i=>!i.title||i.title===i.id?i.id:i.title+'（'+i.id+'）');
      lines.push('任务定义 · '+labels[t.field]+' · '+names.join('、')+(t.include_parents===true?' · 包含父类':''));
    }
    if(lines.length&&typeof source.source==='string'&&source.source)lines.push('定义来源 · '+source.source);
    return lines;
  }
  const specific=r=>!!r.research||definitionNotes(r).length>0||r.requirements.some(c=>c.tunnel||c.kind==='kill'&&c.targets?.length);
  const comparison=row=>row?[summary(row),...evidence(row)].join(' · ')+' · 奖励 '+awards(row):'无记录';
  window.CTWQuestStateText=comparison;
  window.CTWQuestLog=({slot,slotLabel,dialog,invoke,escape,isCurrent,back,live=false,connection})=>{
    const backBtn=back?'<button class="btn" id="ql-back">返回定义</button>':'';
    dialog(live?'本局任务':'存档任务记录',`<section id="quest-log">
      ${live?`<div class="ql-actions"><span class="help" id="ql-world-info"></span>
        <button class="btn soft" id="ql-load">刷新本局</button>${backBtn}</div>`:
      `<div class="ql-actions"><select id="ql-slot" aria-label="存档槽位" disabled><option>正在读取槽位…</option></select>
      <select id="ql-world" aria-label="世界文件" disabled></select><button class="btn soft" id="ql-load" disabled>读取记录</button>
      <button class="btn" id="ql-reload">刷新槽位</button>${backBtn}</div>`}
      <div class="ql-actions"><div id="ql-status" role="status"></div>${live?'':'<button class="btn" id="ql-fields" hidden>世界记录</button><button class="btn" id="ql-pair" hidden>对照本局</button>'}</div>
      ${live?'':'<div id="world-fields" hidden></div><div id="ql-match" hidden></div>'}
      <div class="ql-views" hidden>
        <div class="ql-actions"><div class="segmented">
          <button data-ql-tab="listed">任务栏</button>${live?
          '<button data-ql-tab="pending">待激活</button><button data-ql-tab="other">其余记录</button>':
          '<button data-ql-tab="other">未列入</button><button data-ql-tab="missing">无记录</button><button data-ql-tab="compare">备份差异</button>'}<button data-ql-tab="details">条件核对</button></div>
          <input id="ql-find" type="search" placeholder="搜索任务、条件或 ID" aria-label="查找任务">
          <span class="help" id="ql-count"></span></div>
        <div id="ql-list"></div>
      </div>
      <div class="help" id="ql-hint">${live?'本局读数按刷新时刻显示。任务标记和研究进度分开记录，奖励是否领取未知。':'仅显示磁盘中保留的任务和条件读数。未列入或无记录都不能证明任务已完成，奖励是否领取未知。'}</div>
    </section>`);
    const host=document.getElementById('quest-log'),el=k=>host.querySelector('#ql-'+k);
    const active=()=>host.isConnected && isCurrent(), tabs=[...host.querySelectorAll('[data-ql-tab]')];
    let slots=[],files=[],data=null,mode='listed',serial=0,working=false;
    const selected=()=>slots[Number(el('slot').value)-1];
    const file=()=>files[Number(el('world').value)-1];
    const message=(text,bad=false)=>{el('status').textContent=text;el('status').classList.toggle('gold',bad);};
    const hint=el('hint').textContent;
    let diskStatus=null;
    function restoreDisk(){
      el('match').hidden=true;el('match').replaceChildren();
      el('pair').textContent='对照本局';el('pair').hidden=!data||!window.CTWQuestComparison;
      el('fields').hidden=!data?.fields||!window.CTWDiskFields;
      el('hint').textContent=hint;el('hint').hidden=false;
      if(diskStatus){message(diskStatus.text);el('status').title=diskStatus.title;}
    }
    const clear=()=>{
      data=null;el('status').title='';el('list').replaceChildren();host.querySelector('.ql-views').hidden=true;
      el('find').value='';mode='listed';
      if(!live){
        diskStatus=null;restoreDisk();
        el('fields').textContent='世界记录';
        el('hint').hidden=false;
        const board=host.querySelector('#world-fields');
        board.hidden=true;board.replaceChildren();
      }
    };
    function controls(){
      if(live){
        el('load').disabled=working;
        host.querySelector('.ql-views').hidden=!data;
        return;
      }
      el('slot').disabled=working||!slots.length;
      el('world').disabled=working||files.length<2;
      el('load').disabled=working||!file();
      el('reload').disabled=el('fields').disabled=el('pair').disabled=working;
      host.querySelector('.ql-views').hidden=!data||!el('match').hidden||!host.querySelector('#world-fields').hidden;
    }
    function render(){
      if(!data)return;
      const {journal:j,backup}=data;
      const groups={listed:j.rows.filter(r=>r.listed),other:j.rows.filter(r=>!r.listed&&(!live||r.pending_position===null)),
        pending:live?j.rows.filter(r=>r.pending_position!==null).sort((a,b)=>a.pending_position-b.pending_position):[],
        missing:j.missing,compare:backup?.ok?backup.changes:[],details:j.rows.filter(specific)};
      const labels={listed:'任务栏',pending:'待激活',other:live?'其余记录':'未列入',missing:'无记录',compare:'备份差异',details:'条件核对'};
      tabs.forEach(button=>{
        const key=button.dataset.qlTab;
        button.textContent=labels[key]+' '+(key==='compare' && !backup.ok?'—':groups[key].length);
        button.classList.toggle('active',key===mode);
        button.setAttribute('aria-pressed',String(key===mode));
      });
      const index=new Map(j.rows.map(r=>[r.id,r]));
      const lines=groups[mode].map(r=>{
        const title=escape(r.title||index.get(r.id)?.title||r.id);
        const id='<span>'+escape(r.id)+'</span>';
        const match=(...extra)=>[r.id,r.title,r.description,r.tech,index.get(r.id)?.title,...extra].join(' ').toLowerCase();
        if(mode==='missing')return {search:match(),html:`<div class="ql-missing"><b>${title}</b>${id}</div>`};
        if(mode==='compare')return {search:match(comparison(r.before),comparison(r.after)),html:`<div class="ql-missing"><b>${title}</b>${id}
          <p>备份 · ${escape(comparison(r.before))}<br>所选 · ${escape(comparison(r.after))}</p></div>`};
        const conditions=r.requirements.map(c=>kinds[c.kind]||'未知条件').join('、');
        const link=progressNote(r),more=[...definitionNotes(r),...evidence(r)];
        if(link){
          if(r.research.status==='mismatch'&&typeof r.research.other==='string')more.push('该位置在科技表中对应 '+r.research.other+'，不套用其研究进度。');
          if(['mismatch','missing'].includes(r.research.status)){
            const where=r.research.named_position;
            if(Array.isArray(where)&&where.length===2&&where.every(n=>Number.isInteger(n)&&n>=0)&&where[0]<512&&where[1]<64)
              more.push(`同名科技在第 ${where[1]+1} 列，序号 ${where[0]}。位置不同，未引用进度。`);
            else if(where===null)more.push(live?'本局科技表中没有同名节点。':'本档科技表中没有同名节点。');
            const p=r.research.alignment;
            if(p){
              more.push(`文件行号吻合 · ${p.source} 第 ${p.csv[0]+1} 行、第 ${p.csv[1]+1} 列。整树 ${p.ordinary_nodes} 个普通节点与四列图书馆节点已核对。`);
              more.push(`列首为 ${p.library}，同名节点后移一位。独立节点状态为${['锁定','可研究','已完成'][p.named_state]}，未计入任务进度。`);
              if(p.task_count>1)more.push(`同名研究任务共 ${p.task_count} 条，按各自任务编号保留。`);
            }
          }
          more.push('科技表状态与任务栏分开记录，不能用于确认领奖情况。');
        }
        if(live){
          const queue=r.listed?'任务栏第 '+r.position+' 项':r.pending_position?'待激活第 '+r.pending_position+' 项':'未列入两个队列';
          more.unshift(queue+' · 已读标记 '+(r.marked_read?'有':'无')+' · 完成标记 '+(r.marked_done?'有':'无'));
        }
        if(r.requirements.some(c=>c.tunnel))more.push('连续段仅按现有坐标计算，未推断任务完成情况。');
        return {search:match(conditions,r.progress,awards(r),link,...more),html:`<details>
          <summary>${r.listed||r.pending_position?'<span class="ql-rank">'+(r.position||r.pending_position)+'</span>':''}<b>${title}</b>
          <span class="tag ${link.startsWith('研究待核对')?'gold':''}">${escape(link||r.progress||conditions||'未记录计数')}</span></summary>
          <div class="ql-detail">${id} · ${escape(stateName[r.source]||'未核对')}
            ${r.description?'<p>'+escape(r.description)+'</p>':''}
            <div>条件 · ${escape(conditions||'未记录')}${r.progress?' · '+escape(r.progress):''}</div>
            ${r.tech?'<div>科技 · '+escape(r.tech)+'</div>':''}
            ${more.map(line=>'<div>'+escape(line)+'</div>').join('')}
            <div>${live?'本局':'存档'}奖励 · ${escape(awards(r))}</div></div>
        </details>`};
      });
      const q=el('find').value.trim().toLowerCase().split(/\s+/);
      const shown=lines.filter(l=>q.every(term=>l.search.includes(term)));
      el('count').textContent=shown.length+' / '+lines.length;
      const hint=lines.length?'没有匹配项':mode==='compare'?(backup.ok?'备份与存档的任务栏、条件读数及奖励相同。':backup.error):
        mode==='missing' && !j.definitions?'没有可核对的本地任务定义。':'本组没有记录';
      el('list').innerHTML=shown.map(l=>l.html).join('')||'<p class="help">'+escape(hint)+'</p>';
      el('list').scrollTop=0;
    }
    function validateJournal(j){
      if(!Array.isArray(j?.rows)||j.count!==j.rows.length||j.count>4096||
          j.listed!==j.rows.filter(row=>row.listed).length||!Array.isArray(j.missing)||
          new Set(j.rows.map(row=>row.id.toLowerCase())).size!==j.count||
          !j.rows.every((row,i)=>typeof row.id==='string'&&row.id&&Array.isArray(row.requirements)&&Array.isArray(row.rewards)&&
            (i<j.listed?row.position===i+1&&row.listed===true:row.position===null&&row.listed===false)))
        throw Error('任务记录与名单不一致，请重新读取。');
      if(j.evidence){
        const keys=j.rows.filter(row=>row.source==='technology');
        const matched=keys.filter(row=>progressNote(row).startsWith('科技表')).length;
        if(keys.length!==j.technology||keys.some(row=>!row.research||!validAlignment(row,keys))||
           matched!==j.evidence.linked||keys.length-matched!==j.evidence.unresolved)
          throw Error('科技任务与条件核对数量不符，请重新读取。');
      }
      if(!live)return;
      const pending=j.rows.filter(row=>row.pending_position!==null).sort((a,b)=>a.pending_position-b.pending_position);
      if(!j.evidence||j.pending!==pending.length||pending.some((row,index)=>row.listed||row.pending_position!==index+1)||
          j.rows.some(row=>typeof row.marked_done!=='boolean'||typeof row.marked_read!=='boolean'))
        throw Error('任务标记与本局队列不一致，请重新读取。');
    }
    async function readLive(){
      if(working||!active())return;
      const n=++serial,initial=connection();
      clear();working=true;controls();
      el('world-info').textContent='当前世界 · 只读';
      message('正在核对任务队列和科技记录…');
      try{
        if(!initial?.connected||!initial.pid)throw Error('未连接游戏。请先进入存档世界，或返回查看本地定义。');
        const r=await invoke('get_live_quest_log',{});
        if(!active()||n!==serial)return;
        if(!r?.ok)throw Error(r?.error||'本局任务读取失败');
        const now=connection();
        if(r.live!==true||r.read_only!==true||r.reward_claimed!==null||!now?.connected||
           r.pid!==initial.pid||r.pid!==now.pid||!window.CTWFieldDelta.reportBuild(initial)||r.build!==window.CTWFieldDelta.reportBuild(now)||r.build!==window.CTWFieldDelta.reportBuild(initial)||
           ![r.width,r.height].every(v=>Number.isInteger(v)&&v>=1&&v<=1000)||
           typeof r.signature!=='string'||r.signature.split(':')[1]!==r.width+'x'+r.height||
           !Number.isSafeInteger(r.captured_ms)||r.captured_ms<=0)
          throw Error('本局来源、版本或地图不一致，请刷新连接。');
        const j=r.journal;
        validateJournal(j);
        data=r;render();
        el('world-info').textContent=`当前世界 ${r.width} × ${r.height} · ${new Date(r.captured_ms).toLocaleTimeString()} 读取`;
        const issues=j.catalog_errors?.length||0;
        message(`共 ${j.count} 条 · 任务定义吻合 ${j.known} · 科技研究 ${j.technology}`+
          (j.evidence.unresolved?' · 研究待核对 '+j.evidence.unresolved:'')+(j.conflicts?' · 定义冲突 '+j.conflicts:'')+(issues?' · 定义读取提示 '+issues:''));
        el('status').title='Steam '+r.build+' · PID '+r.pid+(issues?'\n'+j.catalog_errors.join('\n'):'');
      }catch(e){
        if(active()&&n===serial){clear();message(String(e?.message||e),true);}
      }finally{if(active()&&n===serial){working=false;controls();}}
    }
    async function read(){
      if(working||!active()||!file())return;
      const n=++serial,{profile,slot}=selected(),f=file();
      const args={profile,slot,file:f.name,size:f.size,modified_ms:f.modified_ms};
      clear();working=true;controls();message('正在核对任务表、任务栏与备份…');
      try{
        const r=await invoke('get_save_quest_log',args);
        if(!active()||n!==serial)return;
        if(!r?.ok) throw Error(r?.error||'任务记录读取失败');
        const j=r.journal;
        if(!r.read_only||r.live!==false||!Object.keys(args).every(k=>args[k]===r[k])||
          !/^[0-9a-f]{64}$/.test(r.sha256)||
          !r.backup || (r.backup.ok&&!Array.isArray(r.backup.changes))) throw Error('存档来源、任务或名单不一致，请刷新槽位。');
        validateJournal(j);
        data=r;render();
        el('fields').hidden=!r.fields||!window.CTWDiskFields;
        el('pair').hidden=!window.CTWQuestComparison;
        const issues=j.catalog_errors?.length||0;
        message(`${new Date(f.modified_ms).toLocaleString()} · 共 ${j.count} 条 · 任务定义吻合 ${j.known} · 科技研究 ${j.technology}`+
          (j.evidence?.unresolved?' · 研究待核对 '+j.evidence.unresolved:'')+(j.conflicts?' · 定义冲突 '+j.conflicts:'')+(issues?' · 定义读取提示 '+issues:''));
        el('status').title=profile+' · SHA-256 '+r.sha256+(issues?'\n'+j.catalog_errors.join('\n'):'');
        diskStatus={text:el('status').textContent,title:el('status').title};
      }catch(e){if(active()&&n===serial){clear();message(String(e?.message||e),true);}}
      finally{if(active()&&n===serial){working=false;controls();}}
    }
    function worlds(pick){
      clear();
      files=(selected()?.files||[]).filter(f=>/^game\d+\.sav$/i.test(f.name)).sort((a,b)=>a.name.localeCompare(b.name,'en',{numeric:true}));
      el('world').replaceChildren();
      files.forEach((f,i)=>el('world').add(new Option(f.name,String(i+1))));
      const index=files.findIndex(f=>f.name===pick);
      if(index>=0)el('world').value=String(index+1);
      message(selected()?files.length?'请选择世界文件并读取记录。':'此槽位没有世界文件。':'请选择一份存档。');
      controls();
    }
    async function catalog(initial){
      if(!active()||working)return;
      const n=++serial,prior=initial?slot:selected(),previous=file()?.name;
      clear();working=true;controls();message('读取磁盘存档列表…');
      try{
        const c=await invoke('get_save_manager_catalog');
        if(!active()||n!==serial)return;
        if(!c?.ok||!Array.isArray(c.slots))throw Error(c?.error||'存档槽位读取失败');
        slots=c.slots;
        el('slot').replaceChildren(new Option(slots.length?'请选择存档槽位':'暂无存档',''));
        slots.forEach((s,i)=>{
          const opt=new Option(slotLabel(s)+(s.modified_ms?' · '+new Date(s.modified_ms).toLocaleString():''),String(i+1));
          opt.title=s.profile;el('slot').add(opt);
          if(s.profile===prior?.profile && s.slot===prior?.slot) el('slot').value=opt.value;
        });
        working=false;worlds(previous);
        if(initial&&prior&&file())await read();
      }catch(e){
        if(active()&&n===serial){working=false;slots=[];files=[];el('slot').replaceChildren();el('world').replaceChildren();controls();message(String(e?.message||e),true);}
      }
    }
    el('find').oninput=render;
    for(const button of tabs)button.onclick=()=>{mode=button.dataset.qlTab;el('find').value='';render();};
    if(back)el('back').onclick=()=>{if(active())back();};
    if(live){
      el('load').onclick=readLive;
      readLive();
      return;
    }
    el('pair').onclick=async()=>{
      if(working||!data||!active())return;
      if(!el('match').hidden){restoreDisk();controls();return;}
      const n=++serial,initial=connection(),disk=data;
      const {profile,slot,file,size,modified_ms,sha256}=disk,source={profile,slot,file,size,modified_ms,sha256};
      const valid=()=>active()&&n===serial&&disk===data;
      working=true;controls();
      message('正在对照存档与本局的任务、科技和世界事件…');
      try{
        const build=window.CTWFieldDelta.reportBuild(initial);
        if(!initial?.connected||!initial.pid||!build)
          throw Error('对照本局需要连接已适配的游戏版本并进入存档世界。仍可查看磁盘记录。');
        const report=await invoke('compare_live_save_quests',{source,pid:initial.pid,build});
        if(!valid())return;
        window.CTWQuestComparison({host:el('match'),report,file:disk,source,initial,now:connection(),escape});
        el('fields').hidden=true;el('match').hidden=false;el('pair').textContent='返回存档';
        el('hint').textContent='请确认所选存档和本局属于同一世界。地图尺寸相同不能确认来源，结果仅代表本次读取。';
        message(file+' → 本局 '+report.width+' × '+report.height+' · '+new Date(report.captured_ms).toLocaleTimeString()+' 读取');
        el('status').title=profile+' · SHA-256 '+sha256+' · PID '+report.pid;
      }catch(e){
        if(valid()){restoreDisk();message(String(e?.message||e),true);}
      }finally{
        if(valid()){working=false;controls();}
      }
    };
    el('fields').onclick=()=>{
      if(working||!data||!active())return;
      const board=host.querySelector('#world-fields'),show=board.hidden;
      if(show)window.CTWDiskFields(board,escape,data);
      board.hidden=!show;
      el('fields').textContent=show?'返回任务':'世界记录';
      el('pair').hidden=show||!window.CTWQuestComparison;
      if(diskStatus)message(diskStatus.text);
      el('hint').hidden=show;
      host.querySelector('.ql-views').hidden=show;
    };
    el('load').onclick=read;el('reload').onclick=()=>catalog(false);
    el('slot').onchange=()=>{serial++;working=false;worlds();};
    el('world').onchange=()=>{serial++;working=false;clear();message('世界文件已切换，请重新读取。');controls();};
    catalog(true);
  };
})();
