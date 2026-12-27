// Game-native inventory disassembly. A preview is inert. Only an explicit
// confirmation can send a bounded request, and a failed request is never replayed.
window.CTWDismantle=async({invoke,ctx,picks,catalog,escape,picture,active,reply,begin,finish})=>{
  if(document.getElementById('inventory-dismantle'))return;
  const view=document.createElement('dialog');
  view.id='inventory-dismantle';
  view.setAttribute('aria-labelledby','ds-title');
  const q=s=>view.querySelector(s), number=n=>n.toLocaleString('zh-CN');
  const byId=new Map(catalog.map(item=>[item.name_en,item]));
  const title=id=>byId.get(id)?.name_cn||id;
  const label=id=>String(title(id)).slice(0,120);
  const selection=p=>({name_en:p.name_en,slot:p.slot,before:p.qty});
  const rows=picks.map(selection);
  const integer=x=>Number.isSafeInteger(x)&&x>=0;
  const same=(r,p)=>r.name_en===p.name_en&&r.slot===p.slot&&r.before===p.before;
  const stale='世界或库存已变化，请关闭并重新选择。';
  view.innerHTML='<div class="ds-heading"><div><h2 id="ds-title">'+(rows.length>1?'批量分解':'分解物品')+'</h2>'+
    '<p class="help" id="ds-note">正在核对本局的配方和库存…</p></div>'+
    '<button type="button" class="iconbtn" data-ds-close aria-label="关闭分解窗口" autofocus>×</button></div>'+
    '<div class="ds-main"><div class="empty-state" role="status">加载中...</div></div>';
  let running=false,stop=false,settled=false;
  const close=()=>{if(!running)view.close();};
  view.addEventListener('cancel',e=>{if(running)e.preventDefault();});
  view.addEventListener('close',()=>view.remove(),{once:true});
  view.addEventListener('click',e=>{
    if(e.target.closest('[data-ds-close]'))close();
    if(e.target===view){
      const r=view.getBoundingClientRect();
      if(e.clientX<r.left||e.clientY<r.top||e.clientX>r.right||e.clientY>r.bottom)close();
    }
  });
  document.body.append(view);view.showModal();
  const valid=()=>view.open&&view.isConnected&&active();
  const main=q('.ds-main'),note=q('#ds-note');
  function message(s){
    if(!view.isConnected)return;
    note.textContent='未扣减任何物品';
    main.innerHTML='<p class="ds-empty"></p><div class="ds-footer"><button class="btn" data-ds-close>返回库存</button></div>';
    q('.ds-empty').textContent=s;
  }
  let preview;
  try{
    preview=await invoke('preview_inventory_dismantle',{...ctx,rows});
    if(!valid())return message(stale);
    if(!reply(preview)||!Number.isInteger(preview.max_step)||preview.max_step<1||preview.max_step>32||
       !Array.isArray(preview.rows)||preview.rows.length!==rows.length)
      throw Error(preview?.error||'分解预览不完整，请刷新后再试。');
    for(const [i,r] of preview.rows.entries()){
      if(!r||!same(r,rows[i])||typeof r.allowed!=='boolean')throw Error('预览物品与所选内容不符。');
      if(!r.allowed)continue;
      if(r.before<1||!integer(r.safe_count)||r.safe_count<1||r.safe_count>r.before||!integer(r.per_item)||r.per_item<1||r.per_item>9||!Array.isArray(r.materials)||
         !r.materials.length||r.materials.length>9||!/^[a-f0-9]{64}$/.test(r.revision||'')||
         new Set(r.materials.map(m=>m.name_en)).size!==r.materials.length||
         r.materials.some(m=>!byId.has(m.name_en)||m.name_en===r.name_en||
            !integer(m.limit)||m.limit===0||!integer(m.min)||!integer(m.max)||m.min>m.max||m.max>r.per_item||m.max===0))
        throw Error('材料清单与本局库存不符。');
    }
  }catch(e){return message(e?.message||'无法读取原版分解条件。');}

  const options=preview.rows.filter(r=>r.allowed);
  const skipped=preview.rows.filter(r=>!r.allowed);
  const art=id=>'<span class="ds-icon" inert>'+picture(id,label(id))+'</span>';
  const blocked=skipped.length?'<details class="ds-skipped" '+(!options.length?'open':'')+'><summary>已跳过 '+skipped.length+' 种不可分解的物品</summary>'+
    '<div>'+skipped.map(r=>'<div><b>'+escape(label(r.name_en))+'</b><span>'+escape(r.reason||'本局不可分解')+'</span></div>').join('')+'</div></details>':'';
  note.textContent='已选 '+rows.length+' 种 · 可分解 '+options.length+' 种'+(skipped.length?' · 跳过 '+skipped.length+' 种':'');
  if(!options.length){
    main.innerHTML=blocked+'<div class="ds-footer"><button class="btn" data-ds-close>返回库存</button></div>';
    return;
  }
  const random=m=>m.min!==m.max;
  main.innerHTML='<div class="ds-toolbar"><label>每种<input type="number" id="ds-each" min="0" step="1" value="1" aria-label="统一分解数量"></label>'+
    '<button type="button" class="btn small" data-ds-set="each">统一设置</button><div class="ds-spacer"></div>'+
    '<button type="button" class="btn small" data-ds-set="keep">各留 1 件</button><button type="button" class="btn small" data-ds-set="all">填入全部</button></div>'+
    '<div class="ds-grid"><div class="ds-line ds-labels"><span>物品</span><span>库存</span><span>分解数量</span><span>剩余</span><span>本次返还</span></div>'+
    options.map((r,i)=>'<div class="ds-line ds-item" data-ds-row="'+i+'"><div class="ds-name">'+art(r.name_en)+'<span><b>'+
      escape(label(r.name_en))+'</b><small>'+escape(r.name_en)+'</small></span></div><b>'+number(r.before)+'</b>'+
      '<label><input type="number" step="1" min="0" max="'+r.safe_count+'" value="1" aria-label="'+escape(label(r.name_en))+'分解数量" data-ds-qty="'+i+'">'+(r.safe_count<r.before?'<small class="ds-cap">材料空间限 '+number(r.safe_count)+' 件</small>':'')+'</label>'+
      '<span data-ds-left></span><div data-ds-yield></div></div>').join('')+'</div>'+blocked+
    '<div class="ds-info" role="status">按游戏规则抽取材料，经验和科技进度由游戏结算。数量填 0 可跳过，分解后无法撤销。</div>'+
    '<footer class="ds-footer"><div class="ds-totals"></div><button class="btn" data-ds-close>取消</button>'+
    '<button type="button" class="btn primary" data-ds-confirm disabled>确认分解</button></footer>';
  const lines=Array.from(view.querySelectorAll('.ds-item'));
  const inputs=lines.map(row=>row.querySelector('input'));
  // Multiple products can return the same material. Reserve against the
  // largest possible draw cumulatively, including earlier planned deductions.
  // A return never increases the number of items the user agreed to consume.
  function capacity(){
    const projected=new Map(),stock=id=>projected.get(id)??byId.get(id)?.qty??0;
    function available(row){
      let allowed=row.safe_count,limiting='';
      for(const m of row.materials){
        const fits=Math.max(0,Math.floor((m.limit-stock(m.name_en))/m.max));
        if(fits<allowed){allowed=fits;limiting=label(m.name_en);}
      }
      return {allowed,limiting};
    }
    function take(row,n){
      projected.set(row.name_en,stock(row.name_en)-n);
      for(const m of row.materials)projected.set(m.name_en,stock(m.name_en)+n*m.max);
    }
    return {available,take};
  }
  const confirm=q('[data-ds-confirm]'), summary=q('.ds-totals');
  let plan=[];
  function calc(){
    if(running||settled)return;
    const stockPlan=capacity();
    plan=[];let invalid=false,total=0,units=0;
    inputs.forEach((field,i)=>{
      const r=options[i],n=field.valueAsNumber;
      const {allowed,limiting}=stockPlan.available(r);
      const ok=integer(n)&&n<=allowed, line=lines[i];
      field.max=allowed;
      field.setAttribute('aria-invalid',String(!ok));
      line.classList.toggle('ds-omit',ok&&n===0);
      line.querySelector('[data-ds-left]').textContent=ok?number(r.before-n):'—';
      const out=line.querySelector('[data-ds-yield]');
      if(!ok){
        invalid=true;
        out.textContent=limiting?limiting+' 与前面物品共享容量，这里最多可拆 '+allowed+' 件':'请输入 0 至 '+allowed+' 的整数';
        return;
      }
      if(!n){out.textContent=allowed?'跳过':'材料空间不足，已跳过';return;}
      stockPlan.take(r,n);
      plan.push({r,n});total+=n;units+=n*r.per_item;
      const materials=r.materials.map(m=>label(m.name_en)+(m.min===m.max?' × '+number(m.max*n):' '+number(m.min*n)+'–'+number(m.max*n)));
      const variable=r.materials.some(random);
      out.innerHTML=(variable?'<b class="ds-random">随机 '+number(n*r.per_item)+' 件</b>':'')+
        '<span>'+escape(materials.join('、'))+'</span>';
      out.title='每件返还 '+r.per_item+' 份材料，取自 '+r.input_slots+' 格材料、产出 '+r.output_count+' 件的本局配方';
    });
    summary.textContent=invalid?'请检查标红的数量':plan.length+' 种，共 '+number(total)+' 件 · 返还 '+number(units)+' 份材料';
    confirm.disabled=invalid||!total;
    confirm.textContent=invalid||!total?'确认分解':'确认分解 '+number(total)+' 件';
  }
  for(const field of inputs)field.addEventListener('input',calc);
  for(const btn of view.querySelectorAll('[data-ds-set]'))btn.onclick=()=>{
    const how=btn.dataset.dsSet,field=q('#ds-each'),n=field.valueAsNumber;
    if(how==='each'&&!integer(n)){field.focus();field.reportValidity();return;}
    const stockPlan=capacity();
    inputs.forEach((f,i)=>{
      const r=options[i];
      f.value=Math.min(how==='keep'?r.before-1:how==='all'?r.before:n,stockPlan.available(r).allowed);
      stockPlan.take(r,f.valueAsNumber);
    });
    calc();
  };
  calc();

  function validateReceipt(result,r,before,count){
    if(!reply(result)||result.verified!==true||!['applied','stopped'].includes(result.status)||
       !Array.isArray(result.returned)||result.name_en!==r.name_en||result.slot!==r.slot||
       result.requested!==count||!integer(result.processed)||!integer(result.before)||!integer(result.after)||
       result.before-result.processed!==result.after||result.processed>count||
       (result.before!==before&&result.processed>0)||(result.status==='applied')!==(result.processed===count))return false;
    const actual=new Map();
    for(const m of result.returned){
      if(!m||!integer(m.before)||!integer(m.after)||!integer(m.qty)||!m.qty||m.after-m.before!==m.qty||
         !r.materials.some(a=>a.name_en===m.name_en)||actual.has(m.name_en))return false;
      actual.set(m.name_en,m.qty);
    }
    return r.materials.every(m=>{
      const got=actual.get(m.name_en)||0;
      return got>=m.min*result.processed&&got<=m.max*result.processed;
    })&&[...actual.values()].reduce((a,b)=>a+b,0)===result.processed*r.per_item;
  }

  confirm.onclick=async()=>{
    if(running||settled)return;
    calc();
    if(confirm.disabled)return;
    if(!valid()||!begin(plan))return message(stale);
    running=true;
    const total=plan.reduce((n,p)=>n+p.n,0), expected=new Map(plan.map(p=>[p.r.name_en,p.r.before]));
    const actual=new Map(),done=new Map();
    let completed=0,problem='',uncertain=false;
    view.querySelector('[data-ds-close]').disabled=true;
    note.textContent='游戏正在逐件分解，停止后会保留已完成的结果。';
    main.innerHTML='<div class="ds-progress"><div role="status"></div><progress max="'+total+'" value="0"></progress></div>'+
       '<footer class="ds-footer"><button class="btn" data-ds-stop>停止后续分解</button></footer>';
    const bar=q('progress'),where=q('[role="status"]'),stopBtn=q('[data-ds-stop]');
    stopBtn.onclick=()=>{stop=true;stopBtn.disabled=true;stopBtn.textContent='等待当前批次结束…';};
    try{
      outer:for(const {r,n} of plan){
        let remaining=n;
        while(remaining>0){
          if(stop)break outer;
          if(!valid()){problem=stale;break outer;}
          const count=Math.min(remaining,preview.max_step),before=expected.get(r.name_en);
          where.textContent=label(r.name_en)+' · 已分解 '+number(completed)+' / '+number(total)+' 件';
          let result;
          try{
            result=await invoke('dismantle_inventory_chunk',{...ctx,selection:{name_en:r.name_en,slot:r.slot,before},count,revision:r.revision});
          }catch(e){uncertain=true;problem=e?.message||'未收到分解结果';break outer;}
          if(!result?.ok){problem=result?.error||'本局未接受此次分解';break outer;}
          if(!validateReceipt(result,r,before,count)){
            uncertain=true;problem=result?.error||'本批库存回执未能核对';break outer;
          }
          remaining-=result.processed;completed+=result.processed;bar.value=completed;
          expected.set(r.name_en,result.after);
          if(result.processed)done.set(r.name_en,n-remaining);
          for(const m of result.returned){
            actual.set(m.name_en,(actual.get(m.name_en)||0)+m.qty);
            // A previous product may return a later selected input. Allow
            // only that verified increment. Never enlarge the requested n.
            if(expected.has(m.name_en))expected.set(m.name_en,expected.get(m.name_en)+m.qty);
          }
          if(result.status!=='applied'){problem=result.reason||'游戏停止了本次分解';break outer;}
          if(!valid()){problem=stale;break outer;}
        }
      }
    }catch(e){problem=e?.message||'分解过程已中止';uncertain=true;}
    finally{
      stopBtn.disabled=true;
      try{await finish(done);}catch(e){problem=problem||'库存刷新失败，请手动刷新核对。';}
      running=false;settled=true;
      const state=uncertain?'本批结果未确认':problem?'已停止分解':completed===total?'分解完成':'已停止分解';
      q('[data-ds-close]').disabled=false;
      q('#ds-title').textContent=state;
      note.textContent='已核对 '+number(completed)+' / '+number(total)+' 件'+(skipped.length?' · 已跳过 '+skipped.length+' 种':'');
      const list=map=>[...map].map(([id,n])=>'<div>'+art(id)+'<span>'+escape(label(id))+'</span><b>× '+number(n)+'</b></div>').join('');
      main.innerHTML=(problem?'<div class="ds-info ds-warn">'+escape(problem)+(uncertain?' 请先核对实际库存，勿重复分解。':'')+'</div>':'')+
        (done.size?'<div class="ds-result"><section><h3>已分解</h3>'+list(done)+'</section><section><h3>实际返还</h3>'+list(actual)+'</section></div>':'')+
        '<footer class="ds-footer"><button class="btn primary" data-ds-close>返回库存</button></footer>';
      main.querySelector('[data-ds-close]')?.focus();
    }
  };
};
