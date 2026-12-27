// Read-only quest and environment comparisons. Red portal checks live in director-guide.js.
(() => {
  'use strict';
  const labels={quests:'任务与环境'};
  const info={
    quests:'记录标记、任务条件、天气、世界事件和奖励物资。变化可来自其他活动，无法据此确认领奖。',
  };
  const n=v=>Number.isFinite(v)?String(+v.toFixed(3)):'未知';
  const bool=v=>v===true?'是':v===false?'否':'未知';
  const changes={added:'新增',missing:'上次有',changed:'变化'};
  const fields={listed:'在栏',position:'位置',pending:'待办',done:'完成',read:'已读',requirements:'条件',research:'研究',
    status:'状态',progress:'进度',named_position:'同名位置',actual:'实际',target:'目标',value:'数值',count:'数量',
    precipitation:'降水',lightning:'闪电',kind:'种类',state:'状态',
    enabled:'启用',night:'夜间',phase:'阶段',period:'时段',countdown:'倒计时',wave_count:'在场数量',
    portal_count:'门数',spawn_tasks:'生成任务',sites:'落点',counters:'计数',id:'ID',col:'列',row:'行'};
  function fact(v,key){
    if(v==null)return '—';
    if(typeof v==='boolean')return bool(v);
    if(Array.isArray(v))return v.map(x=>fact(x)).join('、')||'无';
    if(typeof v==='object')return Object.entries(v).map(([k,x])=>(fields[k]||k)+' '+fact(x,k)).join(' · ')||'无';
    if(key==='status')return ({matched:'吻合',mismatch:'错位',missing:'缺失',invalid:'异常',unavailable:'未取得',unknown:'未确认'})[v]||v;
    return String(v);
  }
  function values(c){
    const a=c.before,b=c.after;
    if(!a||!b||[a,b].some(v=>typeof v!=='object'||Array.isArray(v)))return [fact(a),fact(b)];
    const keys=[...new Set([...Object.keys(a),...Object.keys(b)])].filter(k=>JSON.stringify(a[k])!==JSON.stringify(b[k]));
    return [a,b].map(v=>keys.map(k=>(fields[k]||k)+' '+fact(v[k],k)).join(' · '));
  }
  window.CTWSceneReview=({invoke,dialog,escape,kind,pid,current})=>{
    if(!Object.hasOwn(labels,kind))return;
    dialog(labels[kind]+' · 只读对照',`<section id="scene-review">
      <div class="sr-line" id="sr-tabs">
        <button class="btn" id="sr-current">当前记录</button><button class="btn" id="sr-diff">与首次对照</button>
        <button class="btn" id="sr-reload">重新取样</button><button class="btn soft" id="sr-read">再读并对照</button></div>
      <div id="sr-summary"></div><div id="sr-form"></div><div id="sr-result" role="status"></div>
      <div id="sr-body"></div><div id="sr-status" role="status"></div><p id="sr-note"></p></section>`);
    const host=document.getElementById('scene-review'),el=k=>host.querySelector('#sr-'+k);
    const alive=()=>host.isConnected&&current();
    const report=(s,warn=false)=>{el('status').textContent=s;el('status').classList.toggle('gold',warn);};
    const table=(headers,rows,none='本次未读到活动记录')=>rows.length?`<table class="v2-table"><thead><tr>${headers.map(s=>`<th>${s}</th>`).join('')}</tr></thead>
      <tbody>${rows.map(row=>`<tr>${row.map(s=>`<td>${escape(String(s??'—'))}</td>`).join('')}</tr>`).join('')}</tbody></table>`:`<div class="empty-state">${escape(none)}</div>`;
    let snapshot=null,busy=false,diff=false,compared=false;
    function lock(v){
      busy=v;
      for(const b of host.querySelectorAll('button,select'))b.disabled=v;
      el('read').disabled=v||!snapshot;el('diff').disabled=v||!compared;el('current').disabled=v||!snapshot;
    }
    function render(){
      const r=snapshot,d=r.data;
      let summary='',body='',form='';
        summary=`${d.rows.length} 条任务 · ${d.rows.filter(x=>x.position!=null).length} 条在栏 · ${d.fields} 个世界字段 · ${d.rewards} 种奖励物资 · ${d.weather??'天气未确认'} · 经验 ${n(d.xp)}`;
        body=table(['任务 / 在栏位置','完成 / 已读 / 待办位置','条件与研究','记录奖励'],d.rows.map(v=>[
          (v.position==null?'':v.position+' · ')+v.title,bool(v.done)+' / '+bool(v.read)+' / '+(v.pending??'—'),
          [v.progress,v.research?({matched:'研究同名同位',mismatch:'研究错位，不套用',missing:'缺失研究',invalid:'研究数据异常'})[v.research]||'研究未确认':''].filter(Boolean).join(' · '),
          [v.xp?'经验 '+v.xp:'',...v.rewards.map(x=>x.name+' ×'+x.count)].filter(Boolean).join('、')||'—']));
      el('summary').textContent=summary;el('result').replaceChildren();
      el('current').setAttribute('aria-pressed',String(!diff));el('diff').setAttribute('aria-pressed',String(diff));
      el('form').innerHTML=diff?'':form;
      if(diff){
        body=table(['记录','变化','首次','本次'],r.changes.map(c=>[c.title,changes[c.status],...values(c)]),'两次可核对的记录相同。');
      }
      el('body').innerHTML=body;el('body').scrollTop=0;
      report((diff?'相隔 '+n((r.current_ms-r.baseline_ms)/1000)+' 秒 · '+r.changes.length+' 项变化 · ':'')+'已核对 '+r.observed+' 项 · 本局只读。');
      lock(false);
    }
    async function read(compare){
      if(busy)return;
      if(!alive()){report('连接已变化，请重新打开。',true);lock(true);return;}
      const token=compare?snapshot?.token:null;
      lock(true);report('正在读取本局…');el('note').textContent=info[kind];el('result').textContent='';
      try{
        const r=await invoke('read_scene_review',{kind,token});
        if(!alive())throw Error('连接已变化，请重新打开。');
        if(!r?.ok)throw Error(r?.error||'场景读取失败');
        if(r.kind!==kind||r.pid!==pid||r.read_only!==true||r.applied!==false||!r.data||!r.token||
          !Array.isArray(r.changes)||compare&&(r.signature!==snapshot.signature||r.token===token||r.baseline_ms!==snapshot.baseline_ms))throw Error('场景或取样来源已变化。');
        snapshot=r;diff=compared=compare;render();
      }catch(e){
        snapshot=null;diff=compared=false;
        for(const k of ['form','body','summary'])el(k).replaceChildren();
        for(const k of ['diff','current'])el(k).setAttribute('aria-pressed','false');
        report(String(e?.message||e),true);
      }finally{if(host.isConnected)lock(false);}
    }
    el('read').onclick=()=>read(true);el('reload').onclick=()=>read(false);
    el('diff').onclick=()=>{diff=true;render();};el('current').onclick=()=>{diff=false;render();};
    read(false);
  };
})();
