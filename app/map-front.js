// A selection and a tool choice are independent. Only an explicit action
// or a click in the opt-in placement tool can issue a command.
window.CTWMapFront = function ({read,canEdit,blocks,names,sample,currentMapSession,sameWorld,invoke,reload,toast,onBusy,showLayer,icon,activate,favorites}) {
  const EMPTY=65535;
  const valid=id=>Number.isInteger(id)&&id>=0&&id<EMPTY;
  const panel=()=>document.querySelector('.map-inspector [data-map-front]');
  const label=blocks.label;
  let choice=null,busy=false,notice=null,generation=0,query='',group='',lastKey='',display=[],fallback=false;
  let scrollJob=0,viewTop=0,picker=null;
  let layer='front',remembered={};
  const chosen=()=>picker?picker.current:choice;
  const activeLayer=()=>picker?.layer||layer;
  const layerName=key=>key==='inner'?'内层':'前景';
  const plane=key=>key==='inner'?'w2':'front';
  const allowed=e=>activeLayer()==='inner'?e?.innerPlaceable:e?.placeable;
  function setLayer(next){
    if(busy||picker||!['front','inner'].includes(next))return false;
    if(next===layer)return true;
    remembered[layer]=choice;
    layer=next;notice=null;lastKey='';viewTop=0;
    choice=Object.hasOwn(remembered,next)?remembered[next]:choice;
    if(!allowed(blocks.entry(choice)))choice=null;
    return true;
  }
  const rowHeight=52;
  const observer=new ResizeObserver(()=>{if(panel())renderRows(true);});
  function reset(){
    generation++;observer.disconnect();picker=null;layer='front';remembered={};
    if(scrollJob)cancelAnimationFrame(scrollJob);
    scrollJob=0;viewTop=0;choice=null;notice=null;display=[];
    query=group=lastKey='';fallback=false;
  }
  function selected(){
    const {data,point,area}=read();
    if(!data || !point || !area || area.left!==area.right || area.top!==area.bottom ||
      area.left!==point.col || area.top!==point.row)return null;
    const {col,row}=point;
    if(col<0||row<0||col>=data.width||row>=data.height)return null;
    const index=row*data.width+col, value=data[plane(layer)][index];
    if(value!==EMPTY&&!valid(value))return null;
    const saved=data[layer+'_edits']?.find(e=>e.col===col&&e.row===row);
    const original=saved?.original;
    const recorded=!!saved && (valid(original)||original===EMPTY) && saved[layer]===value && original!==value;
    return {data,index,col,row,layer,value,original,recorded,conflict:!!saved&&!recorded};
  }

  function mount(){
    const anchor=document.getElementById('map-selection-details');
    if(!anchor)return;
    const section=document.createElement('section');
    section.dataset.mapEdit='1';section.dataset.mapFront='';section.dataset.mwPane='tile';
    section.setAttribute('aria-label','单格方块编辑');
    section.innerHTML=`
      <div class="mw-target-row">
        <div class="mw-target" data-map-front-target><i hidden></i><div><small>目标方块</small><strong></strong></div></div>
        <button type="button" class="btn soft" data-map-front-pick>${icon('target')}取样</button>
      </div>
      <div class="mw-actions">
        <button type="button" class="btn primary" data-map-front-replace>替换</button>
        <button type="button" class="btn" data-map-front-clear>清除</button>
        <button type="button" class="btn" data-map-front-restore>恢复原格</button>
      </div>
      <div class="mf-note" role="status" aria-live="polite"></div>
      <div class="mw-library">
        <div class="mw-head"><h3><span class="mw-library-name">方块库</span> <small class="mw-count"></small></h3>
          <button class="textbtn" data-mw-library aria-expanded="false">${icon('grid')}展开</button>
        </div>
        <div class="mw-query">
          <label>${icon('search')}<input type="search" placeholder="名称 / 编号" aria-label="搜索方块名称或编号"></label>
          <select aria-label="筛选方块" data-mw-kind>
            <option value="">全部分类</option><option value="seen">本图已有</option><option value="fav">我的收藏</option>
            <option value="earth">土石地形</option><option value="ore">矿物</option><option value="plant">植物</option>
            <option value="build">建筑</option><option value="decor">陈设</option><option value="nature">自然</option>
            <option value="other">其他方块</option>
          </select>
        </div>
        <div class="mw-scroll" tabindex="0" role="group" aria-label="可替换的方块"><div class="mw-space"></div></div>
      </div>`;
    anchor.after(section);
    const field=section.querySelector('input'),kind=section.querySelector('select');
    const scroller=section.querySelector('.mw-scroll');
    field.value=query;kind.value=group;
    observer.disconnect();observer.observe(scroller);
    field.oninput=()=>{query=field.value;filter(true);};
    field.onkeydown=e=>{
      if(e.isComposing)return;
      if(e.key==='Enter'&&display.length){
        e.preventDefault();e.stopPropagation();choose(display[0].id,true);
      }
      if(e.key==='ArrowDown')scroller.querySelector('button')?.focus();
    };
    kind.onchange=()=>{group=kind.value;filter(true);};
    scroller.addEventListener('scroll',()=>{
      viewTop=scroller.scrollTop;
      if(scrollJob)return;
      scrollJob=requestAnimationFrame(()=>{scrollJob=0;renderRows();});
    },{passive:true});
    scroller.addEventListener('keydown',e=>{
      const tile=e.target.closest('[data-mw-block]');
      if(!tile)return;
      const columns=scroller._cols||2;
      const offset={ArrowDown:columns,ArrowUp:-columns,ArrowLeft:-1,ArrowRight:1}[e.key];
      if(!offset)return;
      e.preventDefault();e.stopPropagation();
      const pos=Number(tile.dataset.pos)+offset;
      if(pos<0||pos>=display.length)return;
      const y=Math.floor(pos/columns)*rowHeight;
      if(y<scroller.scrollTop)scroller.scrollTop=y;
      else if(y+rowHeight>scroller.scrollTop+scroller.clientHeight)scroller.scrollTop=y+rowHeight-scroller.clientHeight;
      renderRows();
      scroller.querySelector('[data-pos="'+pos+'"]')?.focus({preventScroll:true});
    });
    section.addEventListener('click',e=>{
      const b=e.target.closest('button');
      if(!b||b.disabled)return;
      e.stopPropagation();
      if(b.hasAttribute('data-mw-library'))return expand(!section.classList.contains('mw-open'));
      if(busy||!canEdit())return;
      if(b.hasAttribute('data-mw-block'))return choose(Number(b.dataset.mwBlock),true);
      const source=selected();
      if(!source)return;
      if(b.hasAttribute('data-map-front-pick'))choose(source.value,true);
      else if(b.hasAttribute('data-map-front-clear'))submit(source,EMPTY,false);
      else if(b.hasAttribute('data-map-front-restore'))submit(source,source.original,true);
      else if(b.hasAttribute('data-map-front-replace'))submit(source,choice,false);
    });
    lastKey='';
    return section;
  }
  function openForArea(layer,current,finish){
    const root=panel();
    if(!root||busy||!canEdit())return;
    picker={layer,current,finish,query,group,viewTop};
    root.classList.add('mw-picker');
    root.querySelector('.mw-library-name').textContent=layer==='inner'?'选择内层方块':'选择前景方块';
    query='';group='';
    root.querySelector('input').value='';
    root.querySelector('select').value='';
    expand(true);filter(true);
  }
  function closePicker(value){
    const p=picker;picker=null;
    if(!p)return;
    const root=panel();
    query=p.query;group=p.group;viewTop=p.viewTop;lastKey='';
    if(root){
      root.classList.remove('mw-picker','mw-open');
      root.querySelector('.mw-library-name').textContent='方块库';
      root.querySelector('input').value=query;
      root.querySelector('select').value=group;
      const b=root.querySelector('[data-mw-library]');
      b.setAttribute('aria-expanded','false');b.innerHTML=icon('grid')+'展开';
    }
    if(value!=null)p.finish(value);
  }
  function expand(on){
    if(!on&&picker)return closePicker();
    const root=panel();if(!root)return;
    root.classList.toggle('mw-open',on);
    const b=root.querySelector('[data-mw-library]');
    b.setAttribute('aria-expanded',String(on));
    b.innerHTML=icon(on?'cross':'grid')+(on?'收起':'展开');
    const box=root.querySelector('.mw-scroll');
    box.scrollTop=0;renderRows(true);
    if(on)root.querySelector('input').focus();
    else b.focus({preventScroll:true});
  }
  window.addEventListener('keydown',e=>{
    if(e.key==='Escape'&&panel()?.classList.contains('mw-open')){
      e.preventDefault();e.stopImmediatePropagation();expand(false);
    }
  },true);
  window.addEventListener('pointerdown',e=>{
    const root=panel();
    if(root?.classList.contains('mw-open')&&!e.target.closest('.mw-library'))expand(false);
  },true);
  function filter(resetScroll=false){
    const root=panel();if(!root)return;
    const ids=group==='fav'?favorites():[];
    const key=JSON.stringify([blocks.revision(),group,query,ids,activeLayer()]);
    if(!resetScroll&&key===lastKey)return;
    lastKey=key;
    const normalized=query.trim().toLowerCase();
    const numeric=/^#?\d+$/.test(normalized)?Number(normalized.replace('#','')):null;
    const words=normalized.split(/\s+/).filter(Boolean);
    let total=0;
    display=blocks.rows().filter(v=>{
      if(!allowed(v))return false;
      ++total;
      if(group==='fav'?!ids.includes(v.id):group==='seen'?!(activeLayer()==='inner'?v.inner:v.count):group&&group!==v.kind)return false;
      if(numeric!==null)return v.id===numeric;
      return words.every(w=>v.query.includes(w));
    });
    if(words.length&&numeric===null){
      const score=e=>e.label===normalized||e.key.toLowerCase()===normalized?0:
        e.label.startsWith(normalized)||e.key.toLowerCase().startsWith(normalized)?1:2;
      display.sort((a,b)=>score(a)-score(b));
    }
    const count=root.querySelector('.mw-count');
    count.textContent=(blocks.source()==='observed'?'本图 ':'')+(total===display.length?total:display.length+' / '+total)+' 种';
    const scroller=root.querySelector('.mw-scroll');
    if(resetScroll)viewTop=0;
    renderRows(true);
    scroller.scrollTop=viewTop;
    renderRows();
  }
  function renderRows(force=false){
    const root=panel(),host=root?.querySelector('.mw-scroll');
    if(!host||!host.clientWidth||!host.clientHeight)return;
    const space=host.firstElementChild;
    const cols=Math.max(2,Math.floor((host.clientWidth+5)/(root.classList.contains('mw-open')?178:137)));
    const len=display.length, height=Math.ceil(len/cols)*rowHeight;
    const start=Math.max(0,Math.floor(host.scrollTop/rowHeight)-1),end=Math.min(Math.ceil(len/cols),Math.ceil((host.scrollTop+host.clientHeight)/rowHeight)+1);
    const stamp=cols+'-'+start+'-'+end;
    if(!force&&stamp===host._stamp)return;
    host._stamp=stamp;host._cols=cols;
    space.style.height=height+'px';
    if(!len){
      const message=document.createElement('p');
      message.textContent=group==='fav'?'还没有匹配的收藏方块。':blocks.source()==='loading'?'正在加载方块…':'没有匹配的方块，请换个名称或分类。';
      space.replaceChildren(message);return;
    }
    const wrap=document.createElement('div');
    wrap.className='mw-grid';wrap.style.gridTemplateColumns='repeat('+cols+',minmax(0,1fr))';
    wrap.style.transform='translateY('+(start*rowHeight)+'px)';
    const focus=host.contains(document.activeElement)?document.activeElement.dataset.mwBlock:null;
    for(let i=start*cols;i<Math.min(len,end*cols);i++){
      const item=display[i],b=document.createElement('button');
      b.type='button';b.dataset.mwBlock=String(item.id);b.dataset.pos=i;
      b.setAttribute('aria-pressed',String(chosen()===item.id));b.disabled=busy;
      b.title=[label(item.id),item.key,'本图'+layerName(activeLayer())+' '+(activeLayer()==='inner'?item.inner:item.count)+' 格'].filter(Boolean).join(' · ');
      b.innerHTML='<i data-mw-swatch="'+item.id+'"></i><span><strong></strong><small></small></span>';
      b.querySelector('strong').textContent=item.shortTitle||item.label;
      b.querySelector('small').textContent='#'+item.id;
      wrap.appendChild(b);
    }
    space.replaceChildren(wrap);blocks.swatches(space);
    if(focus)host.querySelector('[data-mw-block="'+focus+'"]')?.focus({preventScroll:true});
  }
  function choose(id,mirror=false){
    if(busy||!valid(id)||!allowed(blocks.entry(id)))return false;
    if(picker){closePicker(id);return true;}
    choice=id;notice=null;
    if(mirror)sample(id);
    if(panel()?.classList.contains('mw-open'))expand(false);
    paint();return true;
  }
  function pick(id){
    if(!canEdit())return toast('先开启「允许编辑」再取样');
    if(busy)return;
    if(id===EMPTY)return toast('这里是空格，请右键选择有方块的位置');
    activate();
    if(!choose(id,true))return toast('该方块属于独立对象或组合部件，无法作为单格目标');
    toast('已取样 '+label(id));
  }
  function paint(){
    const {data,area}=read();
    const active=!!data&&canEdit();
    const root=panel()||(active&&mount());
    if(!root)return;
    if(!active){
      for(const el of root.querySelectorAll('select,input,button'))el.disabled=true;
      return;
    }
    if(blocks.source()==='observed'&&!fallback){
      fallback=true;
      const token=generation;
      names(data).then(items=>{if(token===generation)blocks.backupNames(items);}).catch(()=>{});
    }
    root.dataset.materials=blocks.source();
    const slot=selected();
    const name=layerName(layer);
    root.dataset.editLayer=layer;
    if(!picker&&choice!=null&&!allowed(blocks.entry(choice)))choice=null;
    const disabled=busy||!slot;
    const idValid=valid(choice);
    const target=root.querySelector('.mw-target'),thumb=target.querySelector('i');
    target.querySelector('small').textContent=name+'目标';
    target.querySelector('strong').textContent=idValid?label(choice):'从下方选择方块';
    target.title=idValid?[label(choice),blocks.entry(choice)?.key].filter(Boolean).join(' · '):'';
    thumb.hidden=!idValid;
    if(idValid)thumb.dataset.mwSwatch=choice;
    else thumb.removeAttribute('data-mw-swatch');
    filter();
    for(const el of root.querySelectorAll('input,select,[data-mw-library]'))el.disabled=busy;
    for(const el of root.querySelectorAll('[data-mw-block]')){
      el.setAttribute('aria-pressed',String(Number(el.dataset.mwBlock)===chosen()));el.disabled=busy;
    }
    const pickButton=root.querySelector('[data-map-front-pick]');
    pickButton.title='取选中格的'+name+'为目标，也可右键取样';
    pickButton.disabled=disabled||slot.value===EMPTY||!allowed(blocks.entry(slot.value));
    root.querySelector('[data-map-front-replace]').disabled=disabled||!idValid||choice===slot.value;
    root.querySelector('[data-map-front-clear]').disabled=disabled||slot.value===EMPTY;
    const restore=root.querySelector('[data-map-front-restore]');
    restore.disabled=disabled||!slot.recorded;
    restore.title=slot?.recorded?'恢复'+name+'到 '+label(slot.original):'当前格尚无可恢复的'+name;
    const brush=document.querySelector('[data-map-tool="brush"]');
    if(brush){
      brush.disabled=busy||!idValid;
      brush.title=idValid?'单击地图连续放置 '+label(choice):'先从方块库选择要放置的方块';
    }
    const hint=root.querySelector('.mf-note');
    if(notice&&(!slot||notice.index!==slot.index||notice.value!==slot.value))notice=null;
    const current=notice;
    let text;
    if(busy)text='正在核对'+name+'…';
    else if(!slot)text=area?'已选多格，单击地图选择一格。':idValid?'单击选格再替换，也可以使用连放。':'单击地图选格，右键取样。';
    else if(current?.state==='error')text=current.text;
    else if(slot.conflict)text=name+'已变化，原格记录失效。';
    else if(current)text=current.text+(slot.recorded?' · 原格 '+label(slot.original):'');
    else if(slot.recorded)text='原格 '+label(slot.original)+' · 当前 '+label(slot.value);
    else if(choice===slot.value)text='当前格已经是这种方块。';
    else if(idValid)text=label(slot.value)+' → '+label(choice);
    else text='只改'+name+'，保留'+(layer==='front'?'内层':'前景')+'和水位。';
    hint.dataset.state=busy?'':slot?.conflict?'error':current?.state||'';
    if(hint.textContent!==text)hint.textContent=text;
    blocks.swatches(root);
  }
  function place(){
    const slot=selected();
    if(!slot||!canEdit()||busy)return;
    if(!valid(choice))return toast('请先从方块库选择目标');
    if(choice!==slot.value)submit(slot,choice,false);
  }
  async function submit(slot,target,restore){
    const {data,row,col,index,layer:key,value}=slot,owner=currentMapSession(data),name=layerName(key);
    if(busy||!canEdit()||!owner||key!==layer||target===value||(restore&&!slot.recorded)||
      (!restore&&target!==EMPTY&&!allowed(blocks.entry(target))))return;
    const expectedOriginal=slot.recorded?slot.original:value;
    const token=generation;
    busy=true;
    onBusy(true);
    paint();
    let failure='',reply;
    try{
      try{
        const command=key==='inner'?'map_replace_inner':'map_replace_front';
        reply=await invoke(command,{row,col,[key+'_id']:target,['expected_'+key]:value,restore,...owner});
        if(!reply?.ok)throw Error(reply?.error||name+'操作未确认');
        if(!sameWorld(data,reply)||reply.verified!==true||reply.row!==row||reply.col!==col||
            reply.before!==value||reply[key]!==target||reply.original!==expectedOriginal)
          throw Error(name+'回执与目标不符，请刷新核对');
      }catch(e){failure=String(e?.message||e);}
      if(token!==generation)return;
      const fresh=await reload();
      if(token!==generation)return;
      if(failure)throw Error(failure);
      if(!sameWorld(data,fresh)||fresh[plane(key)][index]!==target)
        throw Error('刷新后'+name+'与目标不符，请核对游戏');
      const stored=fresh[key+'_edits']?.find(r=>r.row===row&&r.col===col);
      if(expectedOriginal!==target && (stored?.original!==expectedOriginal||stored?.[key]!==target))
        throw Error(name+'已变化，请核对原格记录');
      if(expectedOriginal===target && stored)throw Error('原格记录尚未更新，请刷新核对');
      const result=restore?'已恢复原格 · '+name:target===EMPTY?'已清除'+name:name+'已替换为 '+label(target);
      notice={index,value:target,text:result,state:'ok'};
      if(canEdit()&&selected()?.index===index)showLayer(key);
      else toast('('+col+', '+row+') '+result);
    }catch(e){
      if(token===generation){
        notice={index,value:selected()?.value,text:String(e?.message||e),state:'error'};
        if(selected()?.index!==index)toast(notice.text);
      }
    }finally{
      busy=false;
      onBusy(false);
      paint();
    }
  }
  return {paint,reset,choose,pick,place,setLayer,layer:()=>layer,renderRows,openForArea,closePicker,choice:()=>choice,busy:()=>busy};
};
