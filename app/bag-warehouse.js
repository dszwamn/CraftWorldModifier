// A single in-memory review belongs to a single game + full roster. The
// client sends chosen item IDs, never quantities, stock slots or bag addresses.
window.CTWBagWarehouse=(()=>{
  'use strict';
  const natural=n=>Number.isSafeInteger(n)&&n>=0;
  const sameIds=(a,b)=>Array.isArray(a)&&a.length===b.length&&a.every((v,i)=>v===b[i]);
  const tally=rows=>rows.reduce((n,r)=>n+r.count,0);
  const changed='本局或居民名单已改变，请关闭后重新选择。';

  function checkView(v,req){
    if(!v?.ok)throw Error(v?.error||'背包读取失败。');
    if(!v.preview||!natural(v.ticket)||!v.ticket||!Array.isArray(v.people)||!Array.isArray(v.items)||
       !Array.isArray(v.skipped)||v.all!==req.all||v.include_equipment!==req.include_equipment||!sameIds(v.indices,req.indices))
      throw Error('预览和当前选择不一致。');
    const people=new Set(),totals=new Map(),ids=new Set();
    for(const b of v.people){
      if(!natural(b.index)||people.has(b.index)||!natural(b.total)||!b.items||!req.all&&!req.indices.includes(b.index))
        throw Error('背包名单不完整，请刷新。');
      people.add(b.index);let count=0;
      for(const [key,n]of Object.entries(b.items)){
        const id=Number(key);
        if(!natural(id)||!natural(n)||!n)throw Error('背包数量无效。');
        count+=n;totals.set(id,(totals.get(id)||0)+n);
      }
      if(count>b.total)throw Error('待回仓物品超过了背包数量。');
    }
    for(const s of v.items){
      if(!natural(s.id)||typeof s.key!=='string'||!s.key||ids.has(s.id)||!natural(s.before)||!natural(s.count)||
        !s.count||totals.get(s.id)!==s.count||!s.blocked&&s.before+s.count>99999||s.equipment&&!req.include_equipment)
        throw Error('库存与背包物品未能逐项核对。');
      ids.add(s.id);
    }
    if(ids.size!==totals.size)throw Error('物品明细不完整。');
  }
  function matches(r,plan,undo){
    const eq=(got,expected,id)=>Array.isArray(got)&&expected.length===got.length&&
      new Set(got.map(x=>x[id])).size===got.length&&expected.every(x=>{
        const y=got.find(z=>z[id]===x[id]);
        return y&&y.before===x.before&&y.after===x.after&&y.count===x.count&&(id!=='id'||y.key===x.key);
      });
    return r?.ok===true&&r.verified===true&&r.undo===undo&&natural(r.record)&&r.record>0&&
      (undo?r.record===plan.record:r.ticket===plan.ticket)&&r.total===plan.total&&
      eq(r.items,plan.items,'id')&&eq(r.people,plan.people,'index');
  }
  function open({dialog,owner,selected,focus,roster,invoke,current,refresh,notify,picture,escape,markBusy}){
    const single=!!focus, hasSelected=selected.length>0;
    let mode=roster?(hasSelected?'selected':'all'):single?'one':'all';
    const selection=()=>mode==='all'?[]:mode==='one'?[focus.index]:selected.map(d=>d.index);
    const initial=`
      <div class="bw-body" data-bag-panel>
        <div class="bw-toolbar">
          <div class="bw-scopes" role="group" aria-label="回仓范围">
            <button type="button" data-bw-scope="one" ${single?'':'disabled'}>当前矮人</button>
            <button type="button" data-bw-scope="selected" ${hasSelected?'':'disabled'}>已勾选 ${selected.length}</button>
            <button type="button" data-bw-scope="all">全体矮人</button>
          </div>
          <label><input type="checkbox" data-bw-gear> 包含未穿戴装备</label>
          <button type="button" class="btn small" data-bw-refresh>刷新预览</button>
        </div>
        <div class="bw-hint">默认回收金币、资源和食物。保留已穿戴的同类装备、未识别物品和锁定库存。金币规则生效时跳过金币。</div>
        <div class="bw-grid">
          <section class="bw-stock">
            <div class="bw-heading"><b data-bw-heading>回仓物品</b><span data-bw-total></span></div>
            <div class="bw-scroll"><table>
              <thead><tr><th><input type="checkbox" aria-label="全选可回仓物品" data-bw-all></th><th>物品</th><th>件数</th><th>仓库变化</th></tr></thead>
              <tbody data-bw-items></tbody>
            </table></div>
          </section>
          <section class="bw-people">
            <div class="bw-heading"><b>背包明细</b><span>原有 → 剩余</span></div>
            <div class="bw-scroll" data-bw-people></div>
            <div data-bw-skip class="bw-hint" hidden></div>
          </section>
        </div>
        <div class="bw-bottom"><div data-bw-info role="status"></div>
          <button type="button" class="btn" data-bw-undo hidden>撤销上次回仓</button>
          <button type="button" class="btn primary" data-bw-apply disabled>确认回仓</button>
        </div>
      </div>`;
    dialog('背包一键回仓',initial);
    const host=document.querySelector('[data-bag-panel]');
    if(!host)return;
    host.closest('.dialog')?.classList.add('bw-dialog');
    const q=k=>host.querySelector('[data-bw-'+k+']');
    const txt=(k,t)=>q(k).textContent=t;
    const visible=()=>host.isConnected;
    const received=r=>r?.pid===owner.pid&&r.world_session===owner.world_session&&r.roster_key===owner.roster_key;
    let pending=false,serial=0,view=null,step='preview',ids=new Set(),last=null;
    function info(text,status=''){
      txt('info',text);q('info').dataset.state=status;
    }
    function busy(value){
      pending=value;
      for(const b of host.querySelectorAll('[data-bw-scope]')){
        b.disabled=value||b.dataset.bwScope==='selected'&&!hasSelected||b.dataset.bwScope==='one'&&!single;
        b.setAttribute('aria-pressed',String(b.dataset.bwScope===mode));
      }
      q('gear').disabled=value;q('refresh').disabled=value;
      q('apply').disabled=value||step==='done'||step==='error'||!ids.size;
      q('undo').disabled=value;
      host.querySelector('.bw-grid').inert=value;
    }
    function compute(){
      const items=view.items.filter(v=>ids.has(v.id)&&!v.blocked).map(v=>({...v,after:v.before+v.count}));
      const people=view.people.map(b=>{
        const n=Object.entries(b.items).reduce((n,[id,qty])=>n+(ids.has(Number(id))?qty:0),0);
        return {index:b.index,name:b.name,before:b.total,count:n,after:b.total-n};
      });
      return {ticket:view.ticket,items,people:people.filter(x=>x.count),shown:people,total:tally(items)};
    }
    function paint(){
      if(!view)return;
      const undo=step==='undo',done=step==='done',fixed=undo||done;
      const plan=undo?last:done?view:compute();
      const rows=fixed?plan.items:view.items;
      const people=plan.shown||plan.people;
      const choices=rows.filter(x=>!x.blocked);
      txt('heading',undo?'撤销预览':done?(plan.undo?'已放回背包':'已回仓'):'回仓物品');
      txt('total',plan.items.length+' 种 · '+plan.total+' 件');
      const all=q('all');
      all.hidden=fixed;all.disabled=!choices.length||fixed;
      all.checked=!!choices.length&&choices.every(v=>ids.has(v.id));all.indeterminate=!!ids.size&&!all.checked;
      q('items').innerHTML=rows.map(v=>{
        const checked=fixed||ids.has(v.id),after=fixed?v.after:checked?v.before+v.count:v.before;
        const name=escape(v.name||v.key);
        return `<tr data-bw-row="${v.id}" data-selected="${checked}">
          <td>${fixed?'':`<input type="checkbox" aria-label="回仓 ${name}" data-bw-id="${v.id}" ${checked?'checked':''} ${v.blocked?'disabled':''}>`}</td>
          <td><div class="item-cell">${picture(v.key,v.name,v.id)}<div><b>${name}</b>
            <small>${v.equipment?'装备 · ':''}${escape(v.key)}</small></div></div></td>
          <td class="mono">${v.count}</td>
          <td class="mono">${v.blocked?escape(v.blocked):checked?v.before+' → <b>'+after+'</b>':v.before}</td></tr>`;
      }).join('')||'<tr><td colspan="4" class="bw-empty">暂无可回仓物品</td></tr>';
      q('people').innerHTML=people.map(b=>`<div class="bw-dwarf"><span>${escape(b.name)}</span><span class="mono">${b.before} → <b>${b.after}</b></span></div>`).join('')||
        '<p class="bw-empty">没有符合条件的普通矮人</p>';
      q('skip').hidden=fixed||!view.skipped?.length;
      if(!q('skip').hidden)txt('skip','跳过 '+view.skipped.length+' 位 · '+view.skipped.join('、'));
      q('undo').hidden=!last;txt('undo',undo?'取消撤销':'撤销上次回仓');
      q('apply').hidden=done;txt('apply',undo?'确认撤销':'确认回仓'+(plan.total?' '+plan.total+' 件':''));
      q('apply').disabled=pending||!plan.total||done;
      if(undo)info('仅在相关背包和库存均未改变时可撤销。');
      else if(done)info((view.undo?'已撤销 · ':'已回仓 · ')+plan.people.length+' 人，'+plan.total+' 件，背包与库存已核对。','ok');
      else info(plan.total?'将从 '+plan.people.length+' 位矮人回收 '+plan.total+' 件。只转移勾选的物品。':
                          choices.length?'请选择物品。':'没有可回仓的物品，未作修改。');
    }

    async function load(){
      if(pending||!visible())return;
      const rev=++serial;
      step='preview';view=null;last=null;ids.clear();
      for(const id of ['items','people','total','skip'])q(id).replaceChildren();
      txt('heading','回仓物品');txt('apply','确认回仓');
      q('apply').hidden=false;q('all').disabled=true;q('all').checked=false;
      q('all').hidden=false;q('skip').hidden=true;q('undo').hidden=true;
      info('正在核对居民、穿戴装备和库存…');busy(true);
      try{
        if(!current())throw Error(changed);
        const scope={all:mode==='all',indices:selection(),include_equipment:q('gear').checked};
        const v=await invoke('preview_bag_warehouse',{owner,scope});
        if(!visible()||rev!==serial)return;
        if(!current())throw Error(changed);
        checkView(v,scope);
        if(!received(v))throw Error(changed);
        view=v;last=v.last;
        ids=new Set(v.items.filter(s=>!s.blocked).map(s=>s.id));
        busy(false);paint();
      }catch(e){
        if(visible()&&rev===serial){step='error';busy(false);info(String(e?.message||e),'error');}
      }
    }
    function fail(msg){
      step='error';busy(false);q('undo').hidden=true;
      q('apply').disabled=true;
      host.querySelector('.bw-grid').inert=true;
      info(msg,'error');
    }
    async function commit(){
      if(!view||pending||!['preview','undo'].includes(step)||!visible())return;
      if(!current())return fail(changed);
      const undo=step==='undo';
      const plan=undo?last:compute();
      if(!plan?.total||tally(plan.people)!==plan.total||tally(plan.items)!==plan.total)return fail('回仓清单变化，请刷新。');
      busy(true);markBusy(true);info('正在核实背包和库存…');
      let submitted=false;
      try{
        const cmd=undo?'undo_bag_warehouse':'apply_bag_warehouse';
        const args=undo?{owner,record_id:plan.record}:{owner,ticket:plan.ticket,ids:plan.items.map(x=>x.id)};
        submitted=true;
        const answer=await invoke(cmd,args);
        if(!answer?.ok)throw Error(answer?.error||'回仓结果未确认，请核对。');
        if(!current()||!received(answer)||!matches(answer,plan,undo))throw Error('回执与预览不符，请核对游戏，勿重复提交。');
        step='done';view=answer;
        const inverse=row=>({...row,before:row.after,after:row.before});
        last=undo?null:{...answer,undo:true,items:answer.items.map(inverse),people:answer.people.map(inverse)};
        if(visible()){busy(false);paint();}
        else notify((undo?'已撤销回仓 ':'已回仓 ')+plan.total+' 件');
      }catch(e){
        const msg=String(e?.message||e);
        if(visible())fail(msg);else notify(msg);
      }finally{
        markBusy(false);
        if(submitted&&current())try{await refresh();}catch{notify('请手动刷新居民和库存。');}
      }
    }
    for(const b of host.querySelectorAll('[data-bw-scope]'))b.onclick=()=>{
      if(pending||mode===b.dataset.bwScope)return;
      mode=b.dataset.bwScope;load();
    };
    q('gear').onchange=load;q('refresh').onclick=load;
    q('items').onchange=e=>{
      const el=e.target.closest('[data-bw-id]');
      if(pending||!el||step!=='preview'||el.disabled)return;
      const id=Number(el.dataset.bwId);
      if(el.checked)ids.add(id);else ids.delete(id);
      paint();q('items').querySelector('[data-bw-id="'+id+'"]')?.focus({preventScroll:true});
    };
    q('all').onchange=()=>{
      if(pending||step!=='preview'||!view)return;
      ids=new Set(q('all').checked?view.items.filter(s=>!s.blocked).map(s=>s.id):[]);paint();
    };
    q('apply').onclick=e=>{if(e.detail<=1)commit();};
    q('undo').onclick=()=>{
      if(pending||!last||!current())return;
      step=step==='undo'?(view.preview?'preview':'done'):'undo';paint();
    };
    load();
  }
  return Object.freeze({open});
})();
