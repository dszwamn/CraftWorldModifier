// Only item IDs are persistent. A selection is scoped to one visit and
// one inventory snapshot. It never inherits the inventory checkboxes.
window.CTWDisassemblyList=({inventory,itemId,itemKey,stockSource,itemLock,stockBusy,escape:esc,
  itemPicture,paginate,toast,open,available,sourceMessage})=>{
  function setHtml(el,html){
    if(el.rendered!==html){el.rendered=html;el.innerHTML=html;}
  }
  const key='ctw.inventory.disassembly.v1';
  const saved=new Set();
  let storageError=false;
  try{
    const value=JSON.parse(localStorage.getItem(key)||'[]');
    if(Array.isArray(value))for(const raw of value)if(typeof raw==='string'&&raw.trim())saved.add(raw.trim().toLowerCase());
  }catch{storageError=true;}
  const checks=new Map();
  let owner=null,session='',lastItems=null,index=new Map(),all=[];
  const page=()=>document.getElementById('ds-list');
  function commit(){
    checks.clear();
    try{localStorage.setItem(key,JSON.stringify([...saved]));storageError=false;}
    catch{storageError=true;}
    paint();
  }
  function add(rows){
    const before=saved.size;
    for(const row of rows)if(row?.name_en?.trim())saved.add(itemId(row));
    commit();
    const change=saved.size-before;
    toast((change?'已加入分解清单 '+change+' 项':'物品已在分解清单中')+
      (storageError?'，仅本次打开有效':''));
  }
  const matches=(row,query)=>!query||[row.id,row.item?.name_cn,row.item?.category].some(v=>v?.toLowerCase().includes(query));
  const name=r=>r.item?.name_cn||r.id;
  const label=r=>'<div class="item-cell">'+itemPicture(r.item?.name_en||r.id,name(r))+'<div><b>'+esc(name(r))+'</b>'+
    (r.item?'<small>'+esc(r.item.name_en)+'</small>':'')+'</div></div>';
  function rebuild(){
    const items=inventory();
    if(lastItems===items)return;
    lastItems=items;index=new Map();
    for(const item of items){
      const id=itemId(item);
      if(index.has(id)){index.set(id,{id,ambiguous:true});continue;}
      index.set(id,{id,item,key:itemKey(item)});
    }
    all=[...index.values()].filter(r=>r.item);
  }
  function info(row){
    if(row.ambiguous)return '编号重复';
    if(!row.item)return '本局未找到';
    if(row.item.qty<=0)return '无库存';
    if(itemLock(row.item))return '数量已锁定';
    return '';
  }
  function paint(){
    const root=page();
    if(owner!==root){owner=root;checks.clear();session='';lastItems=null;}
    if(!root)return;
    if(!root.dataset.ready)bind(root);
    const ctx=stockSource(),now=JSON.stringify(ctx);
    if(session!==now){checks.clear();session=now;}
    rebuild();
    const valid=!!ctx&&available();
    for(const [id,k] of checks){
      const row=index.get(id);
      if(!valid||!saved.has(id)||!row||row.key!==k||info(row))checks.delete(id);
    }
    const q=s=>root.querySelector(s);
    const query=q('#ds-list-search').value.trim().toLowerCase();
    const addQuery=q('#ds-pick-search').value.trim().toLowerCase();
    const busy=stockBusy();
    const rows=Array.from(saved,id=>index.get(id)||{id}).filter(r=>matches(r,query));
    const visible=paginate('ds-tray',rows,query,paint,busy,saved.size);
    const includeEmpty=q('#ds-empty-items').checked;
    const candidates=all.filter(r=>!saved.has(r.id)&&(r.item.qty>0||includeEmpty)&&matches(r,addQuery));
    const picks=paginate('ds-pick',candidates,addQuery+'/'+includeEmpty,paint,busy);
    const canPick=visible.filter(r=>valid&&!info(r));
    const checkPage=q('#ds-select-page');
    checkPage.disabled=busy||!canPick.length;
    checkPage.checked=!!canPick.length&&canPick.every(r=>checks.has(r.id));
    checkPage.indeterminate=!checkPage.checked&&canPick.some(r=>checks.has(r.id));
    checkPage.onchange=()=>{for(const r of canPick)toggle(r,checkPage.checked);paint();};
    const html=visible.map(r=>{
      const disabled=info(r);
      return '<tr'+(checks.has(r.id)?' class="selected"':'')+'><td><input type="checkbox" aria-label="选择分解 '+esc(name(r))+'" data-tray-check="'+esc(r.id)+'" '+
        (checks.has(r.id)?'checked ':'')+(!valid||busy||disabled?'disabled':'')+'></td><td>'+label(r)+'</td>'+
        '<td class="number">'+(r.item?r.item.qty.toLocaleString():'—')+'</td><td class="help">'+esc(disabled||r.item?.category||'')+'</td>'+
        '<td><button class="textbtn" data-tray-remove="'+esc(r.id)+'" '+(busy?'disabled':'')+' title="仅从分解清单移除">移除</button></td></tr>';
    }).join('');
    const prompt=saved.size?'没有匹配的物品':'清单还是空的。从右侧添加物品，或在库存中勾选后点「加入分解清单」。';
    setHtml(q('#ds-tray-rows'),html||'<tr><td colspan="5"><div class="empty-state">'+prompt+'</div></td></tr>');
    setHtml(q('#ds-pick-rows'),picks.map(r=>'<div>'+label(r)+'<span class="mono">'+r.item.qty.toLocaleString()+'</span>'+
      '<button type="button" class="btn small" data-tray-add="'+esc(r.id)+'" '+(busy?'disabled':'')+'>加入</button></div>').join('')||
      '<div class="empty-state">'+esc(!all.length?sourceMessage()||'暂无物品':'没有可添加的匹配物品')+'</div>');
    q('#ds-selection').textContent='已选 '+checks.size+' 项';
    q('#ds-total').textContent=saved.size+' 项';
    q('[data-tray-preview]').disabled=!valid||busy||!checks.size;
    q('[data-tray-clear]').disabled=busy||!checks.size;
    q('#ds-list-note').textContent=storageError?'本地保存失败，清单仅本次打开有效。':
      valid?'下一步设置数量、查看返还材料。只处理勾选的物品。':sourceMessage();
  }
  function toggle(r,on){
    if(on&&r?.key&&saved.has(r.id)&&!info(r))checks.set(r.id,r.key);
    else if(r)checks.delete(r.id);
  }
  function bind(root){
    root.dataset.ready='yes';
    root.addEventListener('input',e=>{
      if(e.target.id==='ds-list-search'){checks.clear();paint();}
      if(e.target.id==='ds-pick-search'||e.target.id==='ds-empty-items')paint();
    });
    root.addEventListener('change',e=>{
      const id=e.target.dataset.trayCheck;
      if(id!=null&&!stockBusy()){toggle(index.get(id),e.target.checked);paint();}
    });
    root.addEventListener('click',e=>{
      const b=e.target.closest('button');
      if(!b||b.disabled||stockBusy())return;
      if(b.hasAttribute('data-tray-add')){
        const item=index.get(b.dataset.trayAdd)?.item;
        if(item)add([item]);return;
      }
      if(b.hasAttribute('data-tray-remove')){
        if(saved.delete(b.dataset.trayRemove))commit();return;
      }
      if(b.hasAttribute('data-tray-clear')){checks.clear();paint();return;}
      if(b.hasAttribute('data-tray-preview')){
        paint();
        if(checks.size&&stockSource()&&available())open(new Set(checks.values()),root);
      }
    });
  }
  return {add,paint,has:id=>saved.has(id),checked:r=>checks.get(itemId(r))===itemKey(r),reset:()=>checks.clear()};
};
