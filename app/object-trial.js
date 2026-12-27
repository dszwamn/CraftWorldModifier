// Both entry points verify the projected points against the user's exact
// request. Temporary identities never become a save export.
(() => {
  'use strict';
  const nat=n=>Number.isSafeInteger(n)&&n>=0;
  function verify(plan,points,hash,existing){
    if(!plan||plan.reference_sha256!==hash||plan.executed!==false||plan.preserved!==existing||
      !Array.isArray(plan.rows)||plan.count!==points.length||plan.rows.length!==plan.count||
      ![plan.candidates,plan.skipped,plan.inserted].every(nat)||plan.candidates+plan.skipped!==plan.count||
      (plan.verified?plan.proof?.restored_sha256!==hash||plan.inserted!==plan.candidates||plan.inserted===0||
        plan.proof.original!==existing||plan.proof.inserted!==plan.inserted||plan.proof.positions?.length!==plan.inserted:plan.inserted!==0))
      throw Error('演练范围或回退摘要不一致。');
    let n=0;
    const rows=plan.rows.map((v,i)=>{
      const wanted=points[i];
      if(!v||v.id!==wanted.id||v.col!==wanted.col||v.row!==wanted.row||!nat(v.existing)||!nat(v.examples)||typeof v.reason!=='string')
        throw Error('落点与当前排布不符。');
      if(v.reason)return v.reason;
      if(v.existing||!v.examples||!nat(v.sample)||v.trial_index!==n++)throw Error('缺少原型或锚点冲突。');
      if(!plan.verified)return plan.error||'整档未通过';
      const p=plan.proof.positions[v.trial_index];
      if(p?.serial!==v.sample||p.col!==v.col||p.row!==v.row||!Array.isArray(p.rect)||p.rect.length!==4||
        !p.rect.every(Number.isSafeInteger)||![p.front,p.inner,p.other_anchors,p.same_batch].every(nat))
        throw Error('演练前后的记录和落点不一致。');
      return `样本 #${v.sample} · 显示框 ${p.rect[2]-p.rect[0]+1}×${p.rect[3]-p.rect[1]+1} · 前景 ${p.front} 格、内层 ${p.inner} 格 · 其他锚点 ${p.other_anchors} · 同批相交 ${p.same_batch}${p.clipped?' · 超出地图':''}`;
    });
    if(n!==plan.candidates)throw Error('演练计数不一致。');
    const summary=`整档演练 ${plan.inserted} / ${plan.count}，跳过 ${plan.skipped}`+
      (plan.verified?'，已逐字节回退。':plan.error?'，'+plan.error:'。');
    return {rows,summary};
  }
  async function open({host,invoke,detail,map,source,existing,escape,note,active,close}){
    detail.innerHTML=`<section id="ot-layout"><div class="sr-title"><h3>特殊对象排布</h3>
      <button class="btn soft" id="ot-session" hidden>新建布局副本槽</button><button class="btn" id="ot-close">返回</button></div>
      <div id="ot-editor" hidden><label>种类<select id="ot-kind" aria-label="对象种类"></select></label>
      <div class="ot-tools">${[['x','列',map.width-1,0,0],['y','行',map.height-1,0,0],['count','数量',16,1,1],['spacing','间距',12,1,2]]
        .map(([id,title,max,min,n])=>`<label>${title}<input id="ot-${id}" type="number" min="${min}" max="${max}" value="${n}"></label>`).join('')}
      <button id="ot-try" class="btn soft">演练排布</button></div></div>
      <div id="ot-status" role="status">核对目录与同档样本…</div><div id="ot-list" class="sr-links"></div>
      <p class="help">使用同档第一条同类固定记录作样本。布局只保存通过核对的落点，跳过项单列。显示框不代表实际占地，不向存档添加新对象。</p></section>`;
    const box=detail.querySelector('#ot-layout'),el=k=>box.querySelector('#ot-'+k);
    detail.scrollTop=0;
    const current=()=>box.isConnected&&active();
    const show=v=>{if(current())el('status').textContent=v;};
    el('close').onclick=close;
    const read=async batch=>{
      const v=await invoke('plan_saved_objects',{source,batch});
      if(!v?.ok||v.read_only!==true||v.live!==false||v.executed!==false||v.source_sha256!==source.sha256||
        v.width!==map.width||v.height!==map.height||v.existing!==existing)throw Error(v?.error||'存档或对象列表已变化。');
      return v;
    };
    try{
      const {types}=await read(null);
      if(!current())return;
      note('选择起点和间距。没有同类样本的位置会单独列出。');
      types.sort((a,b)=>b.examples-a.examples);
      el('kind').replaceChildren(...types.map(t=>new Option(t.name+' · '+t.id+' · 样本 '+t.examples,t.id)));
      el('editor').hidden=false;
      const selected=()=>types.find(t=>t.id===el('kind').value);
      const button=el('session');
      let generation=0;
      const update=()=>{
        generation++;button.hidden=true;button.onclick=null;
        el('list').replaceChildren();
        const single=selected().single;
        if(single)el('count').value=1;
        el('count').disabled=single;
        el('spacing').disabled=el('count').valueAsNumber===1;
        if(el('spacing').disabled)el('spacing').value=1;
        el('try').disabled=!!box.querySelector('input:invalid')||[...box.querySelectorAll('input')].some(b=>!Number.isSafeInteger(b.valueAsNumber));
        show(`${types.length} 种 · ${existing} 条原记录 · ${single?'仅单个':'每批 1 至 16 个'}`);
      };
      el('editor').oninput=update;
      el('kind').onchange=update;
      update();
      el('try').onclick=async()=>{
        const {id}=selected(),[col,row,count,spacing]=['x','y','count','spacing'].map(k=>el(k).valueAsNumber);
        const batch={id,col,row,count,spacing},ticket=++generation;
        button.hidden=true;button.onclick=null;
        const width=Math.ceil(Math.sqrt(count));
        const points=Array.from({length:count},(_,i)=>({id,col:col+i%width*spacing,row:row+Math.floor(i/width)*spacing}));
        el('editor').inert=true;el('try').disabled=true;el('list').replaceChildren();show('正在核对落点和整档回退…');
        try{
          const {plan}=await read(batch);
          if(!current()||ticket!==generation)return;
          const out=verify(plan,points,source.sha256,existing);
          el('list').innerHTML=points.map((p,i)=>`<button class="btn" data-sr-locate="${p.col},${p.row}" ${p.col>=map.width||p.row>=map.height?'disabled':''}>
            #${i+1} (${p.col}, ${p.row})<small>${escape(out.rows[i])}</small></button>`).join('');
          show(out.summary+'原有 '+existing+' 条记录不变。');
          if(plan.verified&&/^[a-f0-9]{64}$/.test(plan.layout_revision)){
            button.textContent='保存布局 · '+plan.inserted+' 个';
            button.title='新建独立布局副本槽，可撤销、重做和对照存档。跳过 '+plan.skipped+' 个位置';
            button.hidden=false;
            button.onclick=()=>window.CTWTrialFrom({host,button,invoke,current:()=>current()&&ticket===generation,
              origin:{kind:'layout',source,selection:{batch},revision:plan.layout_revision}});
          }
        }catch(e){if(ticket===generation)show(String(e?.message||e));}
        finally{if(current()){el('editor').inert=false;if(ticket===generation)el('try').disabled=false;}}
      };
    }catch(e){show(String(e?.message||e));}
  }
  window.CTWObjectTrial={verify,open};
})();
