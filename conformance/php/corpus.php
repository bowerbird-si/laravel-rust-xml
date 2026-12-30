<?php
require __DIR__."/vendor/autoload.php";
require __DIR__."/oracle.php";
function emit($case) {
 echo json_encode(['input'=>$case,'out'=>dispatch($case)],JSON_THROW_ON_ERROR),"\n";
}
for ($i=0;$i<12000;$i++) {
 $t=['č🌿','a&amp;b','&quot;','zero','0','東京',' space ','alpha'][$i%8].$i;
 $n="urn:n".($i%53);
 $a="<p:a xmlns:p='$n' p:key='$i'>$t</p:a>";
 $body=match($i%12){
 0=>"$t<!--$i-->$a<?test go?>tail",
 1=>"<a>$t</a><a/><b/>",
 2=>"<![CDATA[$t]]>and$a",
 3=>"<x xmlns='$n'><b/>$t</x>",
 4=>"<a id='$i'>$a</a>",
 5=>"<a>$t</a><b>$t</b><a/>",
 6=>"$t<?data $i?>$a",
 7=>"<a><![CDATA[$t]]></a>",
 8=>"<a/><b/>$a",
 9=>"<a>$i</a>\n   $a",
 10=>"<a>é$i</a>",
 11=>["<a$i>","<a id='$i' id='1'/>","&unknown$i;","<a>$i</b>","<p:a id='$i'/>"][intdiv($i,12)%5],
 };
 $xml="<r>$body</r>";
 $kind=($i%12===11)?'':['','mixed','keys','enum','repeat','text'][intdiv($i,12)%6];
 if($i%12===10){$enc=['ISO-8859-1','UTF-16LE','UTF-16BE'][intdiv($i,12)%3];$bytes=$enc==='ISO-8859-1'?iconv('UTF-8',$enc,'<?xml version="1.0" encoding="ISO-8859-1"?>'.$xml):iconv('UTF-8',$enc,"\u{FEFF}".$xml);emit(['bytes'=>base64_encode($bytes),'kind'=>$kind]);}
 else emit(compact('xml','kind'));
 $map=match(intdiv($i,11)%4){0=>[$n=>'x1'],1=>[$n=>''],2=>[$n=>'p'],3=>[]};
 $root=['r',"{".$n."}r","{urn:other}r"][intdiv($i,7)%3];
 $attrs=['a'=>"$i",'z'=>"&\"\t\n",'{' . $n . '}a'=>$t];
 $el=['name'=>'{urn:child}c','attributes'=>$attrs,'value'=>$t];
 $kind='';
 $value=match($i%11){0=>[$t,$el," $i"],1=>[$el,$el],2=>['a'=>['b'=>$t]],3=>['{}a'=>['{'.$n.'}b'=>$t]],4=>"$t]]>next",5=>"<a id='$i'/>",6=>["a$i","b"],7=>[$i,false,null,true],8=>[$el,null,$el,$t],9=>"$t\r\n<>&\"'",10=>['a'=>['attributes'=>$attrs,'value'=>$t]]};
 $kind=match($i%11){4=>'cdata',5=>'fragment',6=>'enum',default=>''};
 emit(compact('root','value')+($map?compact('map'):[])+($kind?compact('kind'):[]));
}
