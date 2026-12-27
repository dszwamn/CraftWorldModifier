// Hash a user-selected save of the reviewed size locally. A fresh Rust preview
// still has to match this exact review before any success message.
window.CTWCopyDigest=async(file,size,source,candidate)=>{
  if (!Number.isSafeInteger(size) || size<8 || size>64*1024*1024 || file.size!==size)
    throw Error('文件长度与预览不符，请选择导出的副本');
  if (!globalThis.crypto?.subtle) throw Error('当前环境无法核对文件摘要');
  const digest=await crypto.subtle.digest('SHA-256',await file.arrayBuffer());
  const actual=Array.from(new Uint8Array(digest),b=>b.toString(16).padStart(2,'0')).join('');
  if (actual===source) throw Error('选中的是原档内容，尚未包含本次预览的变更');
  if (actual!==candidate) throw Error('文件与预览不一致，可能是其他副本或已被改动');
  return actual;
};

// Independent save exports use a single directory. Original bytes may only
// be reported under original/ and only after an explicit opt-in.
window.CTWCopyFilesMatch=(result,file,manifest,keep)=>{
  const path=value=>typeof value==='string'?value.replaceAll('\\','/'):'';
  const project=path(result.project_path);
  const parent=project.substring(0,project.lastIndexOf('/'));
  return !!parent && project===parent+'/'+manifest && path(result.save_path)===parent+'/'+file &&
    (keep?path(result.original_path)===parent+'/original/'+file:result.original_path==null);
};
