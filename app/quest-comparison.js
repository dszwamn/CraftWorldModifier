// Only invoked from an explicitly loaded disk journal. All numbers are
// observations, with neither a world identity nor reward claims implied.
(() => {
  'use strict';
  const int=Number.isSafeInteger, count=(n,max=4096)=>int(n)&&n>=0&&n<=max;
  const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
  const okEntry=v=>v===null||v&&typeof v.listed==='boolean'&&
    (v.listed?count(v.position)&&v.position>0:v.position===null)&&
    Array.isArray(v.requirements)&&Array.isArray(v.rewards)&&typeof v.progress==='string'&&count(v.xp,4294967295)&&
    v.rewards.every(r=>Array.isArray(r)&&r.length===2&&typeof r[0]==='string'&&count(r[1],4294967295));
  const info=e=>['锁定','可研究','已完成'][e.state]+' · '+Number((e.progress*100).toFixed(5))+'%';
  const title=s=>({tasks:'任务变化',tech:'关联科技',fields:'世界事件'})[s];
  function validate(report,file,source,initial,now){
    if(!report?.ok)throw Error(report?.error||'读取本局对照失败');
    const check=v=>{if(!v)throw Error('存档来源、本局连接或对照记录不一致，请重新读取。');};
    const {quests:q,fields:f,research:t,before_count:a,after_count:b}=report,j=file.journal;
    check(report.read_only===true&&report.live===true&&report.reward_claimed===null&&report.same_world_confirmed===false&&
      initial.connected&&now?.connected&&window.CTWFieldDelta.reportBuild(initial)!=null&&
      report.build===window.CTWFieldDelta.reportBuild(now)&&report.build===window.CTWFieldDelta.reportBuild(initial)&&
      report.pid===initial.pid&&report.pid===now.pid&&count(report.pid,4294967295)&&report.pid>0&&
      count(report.captured_ms,8640000000000000)&&report.captured_ms>0&&[report.width,report.height].every(n=>count(n,1000)&&n>0)&&
      typeof report.signature==='string'&&report.signature.split(':')[1]===report.width+'x'+report.height&&
      Object.entries(source).every(([k,v])=>v===report.source?.[k])&&count(a)&&a===j.count&&count(b)&&
      q?.ok===true&&q.before===j.listed&&count(q.after,b)&&Array.isArray(q.changes)&&q.changes.length<=a+b&&
      window.CTWFieldDelta.valid(f)&&(!f.ok||(file.fields?.ok&&f.before===file.fields.count))&&
      count(t?.compared,j.technology)&&Array.isArray(t.changes)&&Array.isArray(t.unresolved)&&
      t.changes.length<=t.compared&&t.compared+t.unresolved.length<=j.technology);
    const index=new Map(j.rows.map(r=>[r.id,r])),seen=new Set();
    const ranks=new Map(j.rows.filter(r=>r.listed).map(r=>[r.id,r.position]));
    let total=a;
    for(const row of q.changes){
      const {id,before,after}=row||{};
      check(typeof id==='string'&&id&&!seen.has(id)&&okEntry(before)&&okEntry(after)&&!same(before,after));
      const old=index.get(id);
      check(!before?!old:old&&old.position===before.position&&old.listed===before.listed&&
        old.progress===before.progress&&old.experience===before.xp&&same(old.requirements,before.requirements)&&
        same(old.rewards.map(r=>[r.id,r.count]),before.rewards));
      if(after?.listed)ranks.set(id,after.position);else ranks.delete(id);
      total+=Number(!before)-Number(!after);seen.add(id);
    }
    check(total===b&&ranks.size===q.after&&new Set(ranks.values()).size===q.after&&[...ranks.values()].every(n=>n<=q.after));
    seen.clear();
    const validTech=(r,id)=>r?.status==='matched'&&r.id===id&&Number.isFinite(r.progress)&&
      (r.state===0?r.progress===0:r.state===1?r.progress>=0&&r.progress<1:r.state===2&&r.progress===1);
    for(const r of t.changes){
      const old=index.get(r?.id);
      check(old?.source==='technology'&&old.tech===r.tech&&!seen.has(r.id)&&validTech(r.before,r.tech)&&validTech(r.after,r.tech)&&
        old.research?.status==='matched'&&old.research.id===r.tech&&r.before.state===old.research.state&&r.before.progress===old.research.progress&&
        (r.before.state!==r.after.state||r.before.progress!==r.after.progress));
      seen.add(r.id);
    }
    for(const id of t.unresolved){
      check(!seen.has(id)&&index.get(id)?.source==='technology');seen.add(id);
    }
    if(f.ok){
      const prior=new Map(file.fields.rows.map(r=>[r.key,r.entry]));
      for(const r of f.changes)check(same(prior.get(r.key)??null,r.before));
    }
    return index;
  }
  window.CTWQuestComparison=({host,report,file,source,initial,now,escape})=>{
    const index=validate(report,file,source,initial,now);
    const {quests:q,research:t,fields:f}=report;
    const describe=window.CTWQuestStateText, board=window.CTWFieldDelta;
    const taskRows=q.changes.map(r=>{
      const sections=[['listed','任务栏'],['position','位置'],['requirements','条件'],['xp','经验'],['rewards','奖励']]
        .filter(([k])=>!same(r.before?.[k],r.after?.[k])).map(row=>row[1]).join('、');
      return [index.get(r.id)?.title||r.id,r.id,!r.before?'仅本局':!r.after?'仅存档':sections,describe(r.before),describe(r.after)];
    });
    const rows={
      tasks:taskRows,
      tech:[...t.changes.map(r=>[index.get(r.id).title,r.id,'进度变化',info(r.before),info(r.after)]),
        ...t.unresolved.map(id=>[index.get(id).title,id,'待核对','记录或位置无法对应，未代入其他节点的进度。'])],
      fields:f.ok?f.changes.map(r=>[board.title(r.key),r.key,'',board.typed(r.before),board.typed(r.after)]):[]
    };
    const notes={
      tasks:'任务记录 '+report.before_count+' → '+report.after_count+' 条 · 任务栏 '+q.before+' → '+q.after+' 条。任务消失不能证明已领取奖励。',
      tech:'可比 '+t.compared+' 项 · 有变化 '+t.changes.length+' 项 · 待核对 '+t.unresolved.length+' 项。只对照同一任务且名称和位置均吻合的科技。',
      fields:f.ok?'世界事件 '+f.before+' → '+f.after+' 项'+(f.unresolved?' · 另有 '+f.unresolved+' 项未解析':'')+'。按保存时的字段值对照。':f.error
    };
    host.innerHTML='<div class="ql-actions"><div class="segmented">'+
      Object.entries(rows).map(([key,items])=>'<button data-qc="'+key+'">'+title(key)+' '+(key==='fields'&&!f.ok?'—':items.length)+'</button>').join('')+
      '</div><input type="search" id="qc-find" placeholder="搜索名称、编号或数值" aria-label="搜索对照结果"></div>'+
      '<div class="help" id="qc-note"></div><div id="qc-rows"></div>';
    const buttons=host.querySelectorAll('[data-qc]'),input=host.querySelector('#qc-find'),body=host.querySelector('#qc-rows');
    let tab='tasks';
    function paint(){
      for(const b of buttons){
        b.classList.toggle('active',b.dataset.qc===tab);
        b.setAttribute('aria-pressed',String(b.dataset.qc===tab));
      }
      host.querySelector('#qc-note').textContent=notes[tab];
      const terms=input.value.trim().toLowerCase().split(/\s+/);
      const matches=rows[tab].filter(r=>terms.every(s=>r.join(' ').toLowerCase().includes(s)));
      body.innerHTML=matches.map(([name,id,status,a,b])=>`<div class="qc-item">
        <b>${escape(name)}</b><small>${escape(id)}</small><span>${escape(status)}</span>
        ${b===undefined?'<p>'+escape(a)+'</p>':'<p>存档　'+escape(a)+'<br>本局　'+escape(b)+'</p>'}</div>`).join('')||
        '<p class="help">'+(rows[tab].length?'没有匹配的变化':tab==='fields'&&!f.ok?'本次未核对世界事件。':
          tab==='tech'&&!t.compared?'本次没有可比较的关联科技。':'可核对的记录没有变化。')+'</p>';
      body.scrollTop=0;
    }
    for(const b of buttons)b.onclick=()=>{tab=b.dataset.qc;input.value='';paint();};
    input.oninput=paint;paint();
  };
})();
