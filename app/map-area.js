// Rectangular map edits. Preview and confirmation use exactly the same plan.
// Only the explicit confirm buttons below can make a request.
// Registered before live-data's capture handlers consume toolbar clicks.
window.addEventListener('click',e=>{
  if(e.target.closest?.('[data-map-tool="select"],[data-map-tool="brush"],[data-map-reset],[data-mw-tab],[data-map-write-toggle],[data-map-front-layer],button[data-page],button[data-go]'))
    document.querySelector('.map-inspector [data-mr-scope="world"][aria-pressed="true"]')?.dispatchEvent(new Event('mr-selection'));
},true);
window.CTWMapArea=function({read,enabled,ready,blocks,editor,icon,invoke,session,sameWorld,dialog,escape,toast,reload,setBusy,after,redraw}){
  const EMPTY=65535;
  const keys=['front','inner'];
  const titles={front:'前景',inner:'内层',water:'水位',explored:'探索'};
  const verbs={fill:'填充',replace:'替换',clear:'清除',environment:'水位与探索'};
  const pane=()=>document.querySelector('.map-inspector [data-mw-pane="area"]');
  const at=(name,root=pane())=>root?.querySelector('[data-mr-'+name+']');
  const field=(name,k,root=pane())=>root?.querySelector('[data-mr-'+name+'="'+k+'"]');
  const targetOK=(k,id)=>k==='front'?blocks.entry(id)?.placeable:blocks.entry(id)?.innerPlaceable;
  const layerKey=k=>k==='inner'?'w2':k;
  const areaKey=a=>a?[a.left,a.top,a.right,a.bottom].join(','):'';
  const size=a=>a?(a.right-a.left+1)*(a.bottom-a.top+1):0;
  const where=a=>'('+a.left+', '+a.top+') → ('+a.right+', '+a.bottom+')';
  const whole=d=>d&&({left:0,top:0,right:d.width-1,bottom:d.height-1});
  const worldKey=d=>d&&JSON.stringify([d.pid,d.signature,d.world_session,d.width,d.height]);
  const undoKey=u=>u&&[u.id,areaKey(u.bounds),u.changes].join('/');
  let mode='fill',active={front:true,inner:false},dest={},source={},focus='front';
  let version=0,notice=null,stats=null,water='',explored='',savedChoice=null;
  let world=null,cached=null,record=null,lastBox='';
  const bounds=({data,area})=>world?whole(data):area;
  function setScope(all){
    const {data,area}=read();
    world=all?{key:worldKey(data),area,box:areaKey(area)}:null;
    water=explored='';
    if(at('water'))at('water').value=at('explored').value='';
    version++;cached=notice=null;
  }
  function worldValid(view){
    return world&&world.key===worldKey(view.data)&&view.area===world.area&&
      areaKey(view.area)===world.box&&view.drag?.tool!=='select';
  }
  const target=k=>dest[k]??editor.choice();
  const shortName=id=>{
    const title=blocks.entry(id)?.shortTitle;
    return title&&!title.startsWith('方块 #')?title+' #'+id:blocks.label(id);
  };
  const live=()=>enabled()&&read().pane==='area';
  function reset(){
    version++;stats=notice=savedChoice=null;
    world=cached=record=null;lastBox='';
    mode='fill';active={front:true,inner:false};dest={};source={};focus='front';water=explored='';
  }
  function recalc(){version++;notice=null;paint();}
  function writeTarget(k,id){
    if(!live()||!ready())return;
    if(!targetOK(k,id))return toast('这个方块暂时无法用于该层');
    active[k]=true;focus=k;dest[k]=id;
    recalc();
  }
  function sample(id){
    if(!live()||mode==='environment'||mode==='clear')return false;
    if(id===EMPTY)toast('请在有方块的位置取样');
    else{
      const k=active[focus]?focus:keys.find(k=>active[k])||'front';
      writeTarget(k,id);
    }
    return true;
  }
  function mount(root){
    root.innerHTML=`
      <div class="mr-modes mr-scope" role="group" aria-label="编辑范围">
        <button type="button" data-mr-scope="selection" aria-pressed="true">选区</button>
        <button type="button" data-mr-scope="world" aria-pressed="false">全图</button>
        <button type="button" data-map-explore-all="1" title="预览全图已探索，保留水位">全图标记已探索</button>
      </div>
      <div class="mr-modes" role="group" aria-label="范围操作">
        <button data-mr-mode="fill">填充</button><button data-mr-mode="replace">替换</button>
        <button data-mr-mode="clear">清除</button><button data-mr-mode="environment">水位 / 探索</button>
      </div>
      <div class="mr-content">
        <section data-mr-blocks>
          ${keys.map(k=>`<div class="mr-layer" data-mr-row="${k}">
            <div class="mr-layer-label">
              <label><input type="checkbox" data-mr-layer="${k}">${titles[k]}</label>
              <small data-mr-total="${k}"></small>
            </div>
            <div class="mr-inputs">
              <select data-mr-source="${k}" aria-label="${titles[k]}原方块"></select>
              <span class="mr-arrow">${icon('arrow')}</span>
              <button type="button" data-mr-target="${k}" aria-label="选择${titles[k]}目标方块">
                <i hidden></i><span></span>${icon('chevronRight')}
              </button>
            </div>
          </div>`).join('')}
          <p class="mr-explain" data-mr-help></p>
        </section>
        <section data-mr-env hidden>
          <div class="mr-layer" data-mr-water-row>
            <div class="mr-layer-label"><label for="mr-level">水位</label><small>0 – 31</small></div>
            <div class="mr-water">
              <input type="number" id="mr-level" data-mr-water min="0" max="31" step="1" placeholder="保持" aria-label="选区水位">
              <button data-mr-preset="0">抽干</button>
              <button data-mr-preset="31">设满</button>
              <button data-mr-preset="">保持</button>
            </div>
          </div>
          <div class="mr-layer">
            <div class="mr-layer-label"><label for="mr-fog">探索状态</label></div>
            <select id="mr-fog" data-mr-explored aria-label="选区探索状态">
              <option value="">保持原状</option><option value="1">已探索</option><option value="0">未探索</option>
            </select>
          </div>
          <p class="mr-explain" data-mr-env-help></p>
        </section>
        <details class="mr-old"><summary>半径填充</summary>
          <div class="mr-radius"><label for="map-radius">半径</label>
            <input id="map-radius" type="number" min="1" max="6" value="2">
            <button class="btn soft" data-map-fill="1">用当前格填充</button>
          </div>
        </details>
      </div>
      <div class="mr-actions">
        <div data-mr-state role="status" aria-live="polite"></div>
        <div class="mr-buttons">
          <button class="btn primary" data-mr-apply disabled>应用到选区</button>
          <button class="btn" data-mr-undo hidden>撤销上次</button>
        </div>
      </div>`;
    at('water').value=water;
    at('explored').value=explored;
    field('scope','world').addEventListener('mr-selection',()=>{
      if(world){setScope(false);paint();}
    });
    root.onclick=e=>{
      const b=e.target.closest('button');
      if(!b||b.disabled||!live()||!ready()||read().drag)return;
      const key=b.dataset;
      if(key.mrScope){
        if((key.mrScope==='world')!==!!world){setScope(key.mrScope==='world');paint();}
      }else if(key.mapExploreAll==='1'){
        setScope(true);mode='environment';explored='1';at('explored').value=explored;
        paint();
        if(world)confirm(false);
      }else if(key.mrMode){
        if(key.mrMode===mode)return;
        mode=key.mrMode;recalc();
      } else if(!world&&'mrPreset' in key){
        water=key.mrPreset;at('water').value=water;recalc();
      } else if(key.mrTarget){
        const k=key.mrTarget;focus=k;
        editor.openForArea(k,target(k),id=>writeTarget(k,id));
      } else if('mrApply' in key)confirm(false);
      else if('mrUndo' in key)confirm(true);
    };
    root.oninput=e=>{
      if(!world&&e.target.matches('[data-mr-water]')){water=e.target.value;recalc();}
    };
    root.onchange=e=>{
      const key=e.target.dataset;
      if(key.mrLayer){
        const k=key.mrLayer;
        active[k]=e.target.checked;
        focus=active[k]?k:keys.find(v=>active[v])||'front';
      }else if(key.mrSource){source[key.mrSource]=Number(e.target.value);focus=key.mrSource;}
      else if('mrExplored' in key)explored=e.target.value;
      else return;
      recalc();
    };
  }
  function each(d,a,action){
    let i=0;
    for(let y=a.top;y<=a.bottom;y++)for(let x=a.left;x<=a.right;x++)
      action(y*d.width+x,i++);
  }
  function inBounds(d,a){
    return d&&a&&['left','top','right','bottom'].every(k=>Number.isInteger(a[k]))&&
      a.left>=0&&a.top>=0&&a.right<d.width&&a.bottom<d.height&&a.right>=a.left&&a.bottom>=a.top;
  }
  function validUndo(d,u){
    return Number.isSafeInteger(u?.id)&&u.id>0&&inBounds(d,u.bounds)&&
      Number.isSafeInteger(u.changes)&&u.changes>0&&u.changes<=size(u.bounds);
  }
  function updateStats(d,a){
    const token=areaKey(a);
    if(stats&&stats.data===d&&stats.key===token&&stats.rev===blocks.revision())return;
    const totals={front:new Map(),inner:new Map()};
    if(inBounds(d,a)&&keys.every(k=>d[layerKey(k)]?.length===d.width*d.height))each(d,a,i=>{
      for(const k of keys){
        const id=d[layerKey(k)][i],set=totals[k];set.set(id,(set.get(id)||0)+1);
      }
    });
    for(const k of keys){
      const list=Array.from(totals[k]).sort(([id,n],[id2,n2])=>(id===EMPTY)-(id2===EMPTY)||n2-n||id-id2);
      if(!totals[k].has(source[k]))source[k]=list[0]?.[0];
      const select=field('source',k);
      select.replaceChildren(...list.map(([id,n])=>new Option(shortName(id)+' · '+n+'格',String(id))));
      if(!list.length)select.add(new Option('先框选',''));
      if(source[k]!=null)select.value=String(source[k]);
    }
    stats={data:d,key:token,rev:blocks.revision(),totals};
  }
  function build(d,a){
    if(!inBounds(d,a))return {reason:'使用「框选」在地图上拖出范围。'};
    const p={bounds:{left:a.left,top:a.top,right:a.right,bottom:a.bottom},mode,expected:{},changes:0};
    const counts={front:0,inner:0,water:0,explored:0};
    if(mode==='environment'){
      const value=at('water');
      if(!world&&!value.validity.valid)return {reason:'水位需要填写 0 到 31 的整数。'};
      if(!world&&water!==''){
        if(!Number.isInteger(Number(water))||Number(water)<0||Number(water)>31)return {reason:'水位需要填写 0 到 31 的整数。'};
        p.water=Number(water);p.expected.water=[];
      }
      if(explored!==''){p.explored=explored==='1';p.expected.explored=[];}
      if(p.water==null&&p.explored==null)return {reason:world?'请选择全图探索状态，水位保持原状。':'设置水位或探索状态，未设置的内容保持原状。'};
    }else{
      for(const k of keys){
        if(!active[k])continue;
        const id=mode==='clear'?EMPTY:target(k);
        if(mode!=='clear'&&!targetOK(k,id))return {reason:'请选择'+titles[k]+'的目标方块。'};
        p[k]={target:id};p.expected[k]=[];
        if(mode==='replace'){
          if(!stats.totals[k].has(source[k]))return {reason:'请选择'+titles[k]+'的原方块。'};
          p[k].source=source[k];
        }
      }
      if(!p.front&&!p.inner)return {reason:'至少选一个图层。'};
    }
    if(Object.keys(p.expected).some(k=>d[layerKey(k)]?.length!==d.width*d.height))
      return {reason:'地图图层数据不完整，请刷新后重试。'};
    each(d,a,i=>{
      let changed=false;
      for(const k of keys)if(p[k]){
        const old=d[layerKey(k)][i];
        p.expected[k].push(old);
        if(old!==p[k].target&&(mode!=='replace'||old===p[k].source)){counts[k]++;changed=true;}
      }
      if(p.water!=null){
        const old=d.water[i]&31;p.expected.water.push(old);
        if(old!==p.water){counts.water++;changed=true;}
      }
      if(p.explored!=null){
        const old=d.explored[i];p.expected.explored.push(old);
        if(old!==Number(p.explored)){counts.explored++;changed=true;}
      }
      if(changed)p.changes++;
    });
    if(!p.changes){
      const reason=world&&p.explored!=null?'所有格子均为“'+(p.explored?'已探索':'未探索')+'”，无需修改。':'所选内容已经符合目标，无需修改。';
      return {reason,counts};
    }
    return {plan:p,counts};
  }
  function preview(d,a){
    const key=[version,worldKey(d),areaKey(a),blocks.revision(),editor.choice()].join('/');
    if(cached?.data!==d||cached?.key!==key)cached={data:d,key,draft:build(d,a)};
    return cached.draft;
  }
  function paint(){
    const root=pane(),view=read();
    if(world&&(!root||!live()||!at('apply')||!worldValid(view)))setScope(false);
    if(!root||!enabled())return;
    if(!at('apply')){
      version++;stats=cached=null;mount(root);
    }
    const {data:d,drag}=view,a=bounds(view);
    const locked=!ready();
    if(!live())return;
    const box=areaKey(view.area);
    if(lastBox!==box){lastBox=box;notice=null;version++;}
    if(record&&d&&(record.world!==worldKey(d)||record.key!==undoKey(d.area_undo)))record=null;
    if(stats&&stats.data!==d)stats=null;
    const env=mode==='environment',replace=mode==='replace',clear=mode==='clear';
    for(const b of root.querySelectorAll('[data-mr-scope]'))b.setAttribute('aria-pressed',String(b.dataset.mrScope===(world?'world':'selection')));
    field('mode','environment').textContent=world?'探索':'水位 / 探索';
    at('water-row').hidden=!!world;
    root.querySelector('.mr-old').hidden=!!world;
    at('explored').setAttribute('aria-label',(world?'全图':'选区')+'探索状态');
    at('env-help').textContent=world?'只改探索状态，水位和方块保持原状。':'只影响选区。水会随地形流动，探索状态会受矮人活动影响。';
    for(const b of root.querySelectorAll('[data-mr-mode]'))b.setAttribute('aria-pressed',String(b.dataset.mrMode===mode));
    at('blocks').hidden=env;at('env').hidden=!env;
    if(drag?.moved){
      at('apply').disabled=true;
      state('松开鼠标完成框选。');return;
    }
    if(!world||replace)updateStats(d,a);
    if(savedChoice!==editor.choice()){savedChoice=editor.choice();notice=null;}
    const draft=preview(d,a);
    for(const k of keys){
      field('layer',k).checked=active[k];
      const row=field('row',k),b=field('target',k),select=field('source',k);
      const id=target(k),has=targetOK(k,id);
      row.dataset.selected=String(active[k]);
      field('total',k).textContent=!active[k]?'保持原状':draft.counts?'变化 '+draft.counts[k]+' 格':'';
      select.hidden=!replace;
      row.querySelector('.mr-arrow').hidden=!replace;
      b.hidden=clear;
      b.title=has?blocks.label(id)+' · 点击更换':'从方块库选择';
      const thumb=b.querySelector('i');
      thumb.hidden=!has;
      if(has)thumb.dataset.mwSwatch=id;else thumb.removeAttribute('data-mw-swatch');
      b.querySelector('span').textContent=has?shortName(id):'选择方块';
      select.title=select.selectedOptions[0]?.textContent||'';
    }
    blocks.swatches(root);
    at('help').textContent=clear?'只清除已勾选图层的方块，水位和探索保持原状。':
      replace?'左侧选原方块，右侧选目标。只换匹配的格子。':
      '点击选择目标，或右键从地图取样。未勾选的图层保持原状。';
    for(const b of root.querySelectorAll('button,select,input'))b.disabled=locked;
    if(world)for(const b of at('water-row').querySelectorAll('button,input'))b.disabled=true;
    for(const b of root.querySelectorAll('[data-mr-preset]'))b.setAttribute('aria-pressed',String(b.dataset.mrPreset===water));
    const plan=draft.plan,undo=validUndo(d,d?.area_undo)?d.area_undo:null;
    const apply=at('apply');
    apply.disabled=locked||!plan;
    const label=world?'全图':'选区';
    apply.textContent=locked?'核对中…':world?'预览全图'+(env?'探索':verbs[mode]):(env?'应用设置':verbs[mode])+(plan?' '+plan.changes+' 格':'到选区');
    at('undo').hidden=!undo;
    at('undo').textContent=undo&&areaKey(undo.bounds)===areaKey(whole(d))?'撤销全图':'撤销上次';
    at('undo').title=undo?'撤销 '+where(undo.bounds)+' 的 '+undo.changes+' 格变化':'';
    const count=plan?.changes||0;
    if(locked)state('正在核对'+label+'…');
    else if(notice)state(notice.text,notice.kind);
    else if(draft.reason)state((world?'全图 '+size(a)+' 格 · ':'')+draft.reason);
    else state(label+' '+size(a)+' 格 · 实际变化 '+count+' 格'+(count>128?' · '+Math.ceil(count/128)+' 批':''));
  }
  function state(text,kind=''){
    const el=at('state');if(!el)return;
    if(el.textContent!==text)el.textContent=text;
    el.dataset.state=kind;el.title=text;
  }
  function summary(plan,counts){
    const rows=[];
    for(const k of keys)if(plan[k]){
      const l=plan[k];
      const value=plan.mode==='replace'?blocks.label(l.source)+' → '+blocks.label(l.target):
        plan.mode==='clear'?'清为空格':blocks.label(l.target);
      rows.push([titles[k],value,counts[k]]);
    }
    if(plan.water!=null)rows.push(['水位',String(plan.water),counts.water]);
    if(plan.explored!=null)rows.push(['探索',plan.explored?'已探索':'未探索',counts.explored]);
    return rows.map(([k,v,c])=>`<li><span>${k}</span><b>${escape(v)}</b><span>${c} 格</span></li>`).join('');
  }
  function confirm(revert){
    if(!live()||!ready())return;
    const initial=read(),d=initial.data,a=bounds(initial);
    if(initial.drag||world&&!worldValid(initial)){paint();return;}
    const owner=session(d);if(!owner)return;
    const stamp=version,undo=revert?d.area_undo:null;
    const map=worldKey(d),box=areaKey(initial.area),prior=undoKey(d.area_undo);
    const choice=editor.choice(),rev=blocks.revision(),root=pane();
    if(revert&&!validUndo(d,undo))return;
    const saved=undo&&record?.world===map&&record.key===prior?record:null;
    const {plan,counts}=revert?{counts:saved?.counts}:preview(d,a);
    if(!revert&&!plan)return;
    const scope=undo?.bounds||plan.bounds,count=undo?.changes??plan.changes;
    const all=areaKey(scope)===areaKey(whole(d)),label=all?'全图':'选区';
    const description=revert?'撤销上次'+label+'编辑':label+(plan.mode==='environment'&&plan.water==null?'探索':verbs[plan.mode])+'预览';
    const details=revert?'<p>仅撤销上次改动的字段。目标已变化时会停止撤销。</p>'+
      (saved?'<ul class="mr-summary">'+Object.entries(saved.fields).map(([k,f])=>
        `<li><span>${titles[k]}</span><b>恢复原值</b><span>${f.indices.length} 格</span></li>`).join('')+'</ul>':
        '<p>当前页面没有匹配的原值记录，撤销后无法逐格核验。</p>'):
      '<ul class="mr-summary">'+summary(plan,counts)+'</ul>';
    const warning=!revert&&(all||d.area_undo)?'<p class="mr-warning">仅修改列出的图层，不会同步调整建筑、物品或角色的位置。应用后将覆盖上一次范围编辑的撤销记录。</p>':'';
    dialog(description,`<div class="mr-confirmation"><p>${label} ${where(scope)} · 共 ${size(scope)} 格</p>
      ${details}<p>实际变化 <b>${count} 格</b>${count>128?'，分 '+Math.ceil(count/128)+' 批处理':''}。${!revert&&plan.water==null?'水位保持原状。':''}</p>${warning}
      <div class="mr-buttons"><button type="button" class="btn" data-action="close-dialog">取消</button>
      <button type="button" class="btn primary" data-mr-confirm>${revert?'确认撤销':all?'确认应用到全图':'确认应用'}</button></div></div>`);
    const b=document.querySelector('[data-mr-confirm]');
    if(!b)return;
    b.onclick=async e=>{
      if(b.disabled||!b.isConnected||e.detail>1)return;
      b.disabled=true;
      document.getElementById('overlay-root').replaceChildren();
      const current=read();
      if(!ready()||!live()||version!==stamp||root!==pane()||current.drag||
        current.data!==d||worldKey(current.data)!==map||!sameWorld(current.data,d)||
        current.area!==initial.area||areaKey(current.area)!==box||undoKey(d.area_undo)!==prior||
        (!revert&&(choice!==editor.choice()||blocks.revision()!==rev||areaKey(bounds(current))!==areaKey(scope)))){
        paint();return toast('范围、地图或设置已变化，请重新预览');
      }
      const fields=revert?saved?.fields:changedFields(plan,counts,d);
      if(!revert&&!fields){
        stats=cached=null;paint();return toast('地图原值已变化，请重新预览');
      }
      await submit({owner,d,plan,undo,scope,count,counts,fields,prior,all});
    };
  }
  const readValue=(arr,i,k)=>k==='water'&&arr?.[i]!=null?arr[i]&31:arr?.[i];
  const targetValue=(plan,k)=>plan.mode==='environment'?Number(plan[k]):plan[k].target;
  // Validate the complete preimage once on confirmation. Keep only changed
  // (layer,index) pairs for the one undo slot, never a second full map.
  function changedFields(plan,counts,d){
    const fields={};
    for(const [k,values] of Object.entries(plan.expected)){
      const data=d[layerKey(k)],target=targetValue(plan,k);
      const indices=new Uint32Array(counts[k]),original=new Uint16Array(counts[k]);
      let n=0,stale=false;
      each(d,plan.bounds,(i,j)=>{
        const old=values[j];
        if(readValue(data,i,k)!==old)stale=true;
        if(old===target||plan.mode==='replace'&&old!==plan[k].source)return;
        indices[n]=i;original[n++]=old;
      });
      if(stale||n!==counts[k])return null;
      if(n)fields[k]={indices,original};
    }
    return fields;
  }
  function mismatch(fields,newMap,plan){
    const issues=[];
    for(const k of Object.keys(plan?plan.expected:fields)){
      const data=newMap[layerKey(k)];
      let n=0;
      if(plan){
        const target=targetValue(plan,k);
        each(newMap,plan.bounds,(i,j)=>{
          const old=plan.expected[k][j];
          const desired=plan.mode==='replace'&&old!==plan[k].source?old:target;
          if(readValue(data,i,k)!==desired)n++;
        });
      }else{
        const {indices,original}=fields[k];
        for(let j=0;j<indices.length;j++)
          if(readValue(data,indices[j],k)!==original[j])n++;
      }
      if(n)issues.push(titles[k]+' '+n+' 格');
    }
    return issues.join('、');
  }
  async function submit({owner,d,plan,undo,scope,count,counts,fields,prior,all}){
    notice=null;setBusy(true);
    let result,fresh,message='',kind='error';
    const command=undo?'map_undo_selection':'map_apply_selection';
    try{
      let failure='';
      try{
        result=await invoke(command,undo?{...owner,undo_id:undo.id}:{...owner,plan});
        if(!result?.ok)throw Error(result?.error||'范围操作未确认');
        if(!sameWorld(d,result)||result.verified!==true||result.changed!==count||
          result.cells!==size(scope)||result.batches!==Math.ceil(count/128)||
          (result.bounds&&areaKey(result.bounds)!==areaKey(scope))||
          (counts&&result.layers&&Object.keys(counts).some(k=>result.layers[k]!==counts[k])))
          throw Error('范围回执与预览不符，请刷新核对');
      }catch(e){failure=String(e?.message||e);}
      if(!sameWorld(d,read().data))return;
      fresh=await reload();
      if(failure)throw Error(failure);
      if(!sameWorld(d,fresh)||worldKey(d)!==worldKey(fresh)||!inBounds(fresh,scope))throw Error('刷新后地图已变化，请重新核对');
      if(undo){
        if(fresh.area_undo)throw Error('撤销结果未确认，请刷新核对');
        record=null;
        if(!fields)throw Error('撤销请求已处理，缺少匹配的原值记录，无法确认恢复结果');
      }
      const delta=mismatch(fields,fresh,plan);
      if(delta)throw Error((undo?'撤销后原值不符，':'刷新后读回不符，')+delta+'，请核对游戏');
      if(plan){
        const next=fresh.area_undo,key=undoKey(next);
        record=null;
        if(next||result.undo_id!=null){
          if(!validUndo(fresh,next)||key===prior||next.changes!==count||areaKey(next.bounds)!==areaKey(scope)||
             (result.undo_id!=null&&next.id!==result.undo_id))throw Error('撤销记录与回执不符，请刷新核对');
          record={world:worldKey(d),key,fields,counts};
        }
      }
      message=(undo?'已撤销':'已应用')+(all?'全图':'选区')+' '+count+' 格'+(result.batches>1?' · '+result.batches+' 批':'');
      kind='ok';
      if(plan&&live()&&areaKey(bounds(read()))===areaKey(scope)){
        after(plan);savedChoice=editor.choice();
      }
    }catch(e){
      message=String(e?.message||e);
    }finally{
      if(message&&live()&&sameWorld(d,read().data))notice={text:message,kind};
      else if(message)toast(message);
      setBusy(false);
      redraw();
    }
  }
  return {paint,reset,sample};
};
