#!/usr/bin/env python3
"""Real source -> checked JSON -> independent consumer -> untouched C++17."""

import argparse
import base64
from contextlib import ExitStack
import hashlib
import json
import os
from pathlib import Path
import platform
import shlex
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
SOURCES = ROOT / "tests" / "generated"
WIRE_VERSION = 14
EXPECTED = {
    "readable-report": b"reports/daily.txt: 8\n",
    "reader-header-scratch": b"if 2\nif 2\nrepeat 2\nrepeat 1\nexpired 0\n"
    b"line left\nline right\neof:[]\nappend 2\nempty 2\n",
    "readable-control": b"for:4:5\nwhile:2\nwhile:0\nuntil:2\nnumber:42\nstatus:256:0\nfalse:1\nsize:2\n",
    "control-header-effects": b"prefix:5:10\nbody:3\nstep:4\nhit:1\nhit:2\nlazy:2\n"
    b"index:0\nindex:1\nindex:3\nupdate:4:10\n",
    "control-counted": b"0:one\n1:one\n2:one\nouter:3\n1:one\n1:two\n2:one\nround:2\n"
    b"capture:a:c\n",
    "readable-expressions": b"/home/reader/.log/local-tnl /home/reader/.log/local-tnl 7 A\0B\n"
    b"reader/local\nreader local\n7/0/14/7/1\n",
    "expression-failures": b"ERR:0:old\n",
    "source-names": b"position:collection:local:source-pending:local-slot:local-arguments\n"
    b"one:global-temp:stored-loop\nkeyword:literal-suffix\nbinding:binding\n"
    b"begin:argument\nnamed-main\nnull-call\n"
    b"visible:library:end-marker:error-marker:constant\n"
    b"source-status:source-shutdown:source-helper:std-binding:sash-binding\n"
    b"lower:upper:double\nexit:source-shutdown:source-status\n",
    "source-name-scopes": b"first:capture:nested:local-temp:capture-temp:"
    b"capture-keyword:enclosing:nested-literal\n"
    b"sibling:global:local-temp:first\nsecond:global\nelement:read:preserved\n",
    "attest-convert-values": b"wider:0x2a:168\nconst:+0o17:16\nlazy:0:7\nlogical:0:1\n"
    b"integer:0:0\ninteger:+0:0\ninteger:-0:0\ninteger:00017:17\ninteger:+17:17\n"
    b"integer:-0x80:-128\ninteger:0B101:5\ninteger:0o17:15\n"
    b"integer:9223372036854775807:9223372036854775807\n"
    b"integer:-9223372036854775808:-9223372036854775808\n"
    + b"invalid:1:0\n" * 13
    + b"braced:12:36\ntyped:22:42:23\nprior:statement:170\nprior:caught:2\nprior:failed:0\n",
    # DD121 normalizes if ! attest into swapped unnegated arms, including status.
    "attest-convert-contexts": b"local:7:21\nlocal:false:1:0\ncapture:11:22\nsecond:5:6\n"
    b"fresh:3:5\nfresh:false:1:0\nfresh:0:2\nfresh:4:6\ninput:17:34\n"
    b"negated:1:0\nresolved:9\nor:1:0\nunchanged:8:bad\n",
    "attest-convert-failure": b"ERR:1:77:bad\n",
    "collection-pairs": b"pairs:7:b,old,a,one,b,two,tail\ndrop:2:one:two\n"
    b"fill:3:tail\nduplicate:2:tail\nempty-key:3:tail\nrequired:2:[]:value\n"
    b"empty:0:0:0\nbinary:v\0y:\0\nsparse:3:2:value:tail\n",
    "collection-pairs-contexts": b"slot:2:value:last:gone:3\nprivate:2:value:tail\n"
    b"args:2:one:two\nforced:value:2\nscratch:1:value\nscratch:0:\n",
    "collection-pairs-failure": b"ERR:1:1:kept:0:0:0:3\n",
    "collection-keys": b"snapshot:4:prefix,,a,z\nappend:7:prefix,,a,z,,a,m\n"
    b"no-keys:7\nautomatic:a,b\nslots:before,a,b\nscratch:2:a,b\nscratch:0:\n"
    b"binary:a\0k,b\0k\n",
    "compound-values": b"scalar:prefix\0tail:7\narray:Az:z:[]:4\nintegers:12:10:3\n"
    b"map:Mz:z:3\ncounts:7:3:0:4\n",
    "compound-arithmetic": b"values:9:-1:3:-3:-2\nsizes:2:3\n"
    b"bound:-9223372036854775807\nshifts:0:-1\n",
    "compound-order": b"array:1:1:15:200\nmap:2:second:Lx:kept\nscalar:Ax:15\n"
    b"int-map:3:second:7:200\narithmetic:4:32:4\ntext-array:5:1:beforex:after\n",
    "compound-failure": b"ERR:5:7:old:9223372036854775807:1:1:1:kept:1:9\n",
    "core-substring": b"scalar:[cdef]:[]:[]:[cd]\nnegative:[ef]:[bcd]:[abc]:[]\n"
    b"limits:[]:[abcdef]:[bcdef]:[]\nempty:[]:[]\nbytes:[\xc3]:[\xa9\0]:[\0Z]\n"
    b"slots:[cde]:[def]:[]:[]\nsizes:2:2\nkey:[bc]:1:[ha]\nvalues:bcd:ab/ef\n",
    "collection-attests": b"valid\nscalar:1\narray:1\nmap:1\nregex:1\ndone\n",
    "core-lists": b"[begin]\n[two words]\n[]\n[three]\n[fallback]\n[end]\n[]\n"
    b"[two words]\n[]\n[three]\n[0]\n[a\0b]\n[]\n5:two words:[]:after\n"
    b"[value]\nvalue\n[3]\n[5]\n[0]\n9,3,5,10,3,5\n3,5\n",
    "core-required": b"ERR:1:old\n",
    "collection-iteration": b"value:first\nvalue:changed\nvalue:new\n"
    b"number:3\nnumber:7\nargument:alpha\nargument:two words\n"
    b"erased:first\nerased:third\ninserted:first\ninserted:first\ninserted:last\n",
    "directory-glob": b"prefix\na.txt\nb.txt\nfolder.txt\n.hidden\na.txt\n"
    b"none:0\npartial:1:6:prefix\ninvalid:1:6\nnul:1:6\nempty:6\n",
    "directory-rglob": b"prefix\na.txt\nb.txt\nfolder.txt\n.hidden\nb.txt\na.txt\n"
    b"empty:7:1\nmissing:1:7\n",
    "directory-lists": b"head\na.txt\nb.txt\nfolder.txt\n*.txt\n*\n.hidden\ntail\na.txt\n"
    b"loop:b.txt\nloop:.hidden\nliteral:files/*.txt\ndone\n",
    "directory-publication": b"partial:1:1:kept:1\nfresh:2\nempty:0\n",
    "directory-operands": b"first\nready:1\nsecond\nERR:7:2:0\n",
    "core-lookups": b"arg:argument\nempty:[]\nabsent:[]\nenv:value\nenv-empty:[]\n"
    b"env-absent:[]\ndiscard:[]\nenv-discard:[]\ndefault-empty:[]\n"
    b"default-present:argument\nordered:value:1\nfallback:fallback:2\nindex:argument:99:12\n",
    "core-strings": b"upper:ABC\0Z\nlower:abc\0z\njoin:,last,tail\n"
    b"numbers:7/0/-12/9223372036854775807\nempty:[]\nslot:\0last\0tail\n"
    b"args:3:first//last:first\ncaptured:first,,last\n",
    "core-shapes": b"int:yes\nint:no\nint:yes\nint:no\nint:no\n"
    b"spaced\ngraphic\nempty\nnonascii\ncounted-nul\n",
    "collection-slices": b"middle:two\nself:zero/two/last/two/last\ninteger:30\n"
    b"empty:0:prefix\nargs:second/third\nargs:\nslots:prefix,two\nordered:changed:11\n",
    "collection-argv": b"append:4:prefix:one:[]:last\nkept:4:last\n"
    b"first:2:[]:last\nsecond:2:[]:last\nempty-scratch:0\n",
    "collection-unset": b"zero:0:0:0:0\ncells:0:0\nslots:0:0\n",
    "path-values": b"path:[plain]:[plain]\npath:[name]:[dir]\npath:[]:[dir/name]\n"
    b"path:[]:[]\npath:[b]:[/a]\npath:[b]:[a/]\n"
    + b"clean\n" * 5 + b"rejected\n" * 10 + b"ordered:old:7:dir\n",
    "filesystem-tests": b"regular\ndirectory\nowner\ndangling\nkinds\nempty\ntime\n"
    b"same\nmissing\nmissing-empty\nnul\n",
    "filesystem-paths": b"entered\nmissing:1\nunchanged\ncreated\nspelled\ndefault\n"
    b"missing:[]:1\nempty:[]\nnul:[]\ndiscard:[]\ncwd-missing:[]:1\ncwd-discard:[]\n",
    "core-boundaries": b"ERR:1:old:1:kept:0\n",
    "lookup-names": b"present:[prefix=value]\nselected:[prefix=value]\n"
    b"present:[]\nselected:[]\n" + b"absent:[]\nselected:[fallback]\n" * 2
    + b"present:[value]\nselected:[value]\npresent:[blank]\nselected:[blank]\n",
    "capture-reader-pipelines": b"complete:2:first\nsecond\nempty:2:\ndiscard:3:payload\n"
    b"break:4:first\nreturn:5:chosen\ndone:5\n",
    "status-forwarding-values": b"and-skip:-257:1\nor-skip:0:101\nand-run:257:211\n"
    b"or-run:257:222\nnegated:0:223\nyes:true:0:test\nno:false:1:test\n"
    b"zero:false:1:arithmetic\nnonzero:true:0:arithmetic\ncapture:7\npipeline:1:pipeline\n",
    "status-forwarding-readers": b"data:false:1\neof:true:0\nleft:false:0\nright:false:1\n"
    b"redirected:false:0\ncapture:false:0\nreader:false:0\n",
    "status-forwarding-barriers": b"ERR:1:9:old\n",
    "redirected-results": b"status:-257\ninteger:257\nexternal:9\necho:0\nwrite:0\nnoop:0\n"
    b"slot:257:changed\noutput\ndata:true:0\noutput\neof:false:0\n"
    b"capture:false:0:output\nreader:-257\nvoid-capture:start:calls:7\n",
    "redirected-setup": b"ERR:1:0\n",
    "redirected-barriers": b"ERR:1:9\n",
    "redirected-restoration": b"inside\nhandled:true:0:9\n",
    "slurp-values": b"empty:[][]\nbytes:[A\0B\r]\ninteger:[integer-path]\nlarge:["
    + b"x" * 16384 + b"\0tail\r]\nstatus:257:integer-path:257\n",
    "slurp-contexts": b"one:first\ntwo:first\nouter:inner:first\norder:first:first:second:1\n",
    "slurp-publication": b"ERR:1:1:old\n",
    "functions": b"before\nafter\nleft\nright\n<kept>\n<>\nkeyword\nyes\nstatus=7\n"
    b"integer-stdout\nanswer=42\ninteger-stdout\n",
    "control": b"total=8 index=5\nremaining=2\nremaining=0\n",
    "collections": b"changed 9 updated 12\nsizes=2,3,2,2\n"
    b"absent=<>/0/<>/0\npresent=<>/0\nsizes=2,3,2,2\n"
    b"b=new-b\nd=new-d\nf=\nvisits=3 size=4\nold:a=<>\nold:b=<>\n",
    "exact": b"-9223372036854775808 9223372036854775807\nremainder=0\n"
    b"left=-9223372036854775808 right=-1\nlazy=7\n<> bytes=4\nA\0\nBend\n",
    "captures": b"before:old\nsuccess:<A\0B>\nfailure:7:<F\0G>\n",
    "capture-bodies": b"after:[<A\0B>\ntail\r]\nbytes:131075\nstructured:onetwo\n",
    "capture-scopes": b"one:<fresh:inside>\ntwo:<:inside>\n"
    b"scoped:argument:enclosing:slot:enclosing\nanswer:9\nstatus:named\n"
    b"forwarded:before:ending\n",
    "capture-readers": b"returned:prefix:row\nanswer:23\n"
    b"outer-one:stdin-one\nouter-two:stdin-two\n",
    "capture-jobs": b"parent:[first\nlater\nlast]\njob:child\nstage:child\n",
    "capture-descriptors": b"capture:captured\nredirect:single\nrestored-closed\n",
    "capture-publication": b"",
    "capture-function-failure": b"ERR:1:9:old\n",
    "buffer-bodies": b"after:[<A\0B>\ntail\r]\nempty:<>\nbytes:131075\n"
    b"structured:onetwo\nclosed:[buffer\ncomplete]\n",
    "buffer-nesting": b"captured:[before\n<stage-buffer>\n"
    b"<internal\nmemory-inside\nexternal>\nafter]\n",
    "buffer-scopes": b"one:<fresh:inside>\ntwo:<:inside>\n"
    b"scoped:argument:enclosing:slot:enclosing\nanswer:9\nstatus:named\n"
    b"forwarded:before:ending\n",
    "buffer-readers": b"returned:prefix:row\nanswer:23\n"
    b"outer-one:stdin-one\nouter-two:stdin-two\n",
    "buffer-publication": b"",
    "operand-order": b"old T1 new\nold:T2:new\nold/T3/new\nold/T4/new\n"
    b"discard:5:new\nleft:right:\ninteger\n0:1:1\nold/T6/new\ncell:kept:changed\n",
    "operand-lazy": b"or:0\nand:1\nsecond:2\nhits:2\n",
    "operand-kernel": b"pipeline:[prefixA\0Bsuffix]\ngeneral:[prefixinside\noutsidesuffix]\n"
    b"nested:[prefixnumber:v7suffix]\nignored:[prefixignoredsuffix]\n",
    "operand-contexts": b"scope:word:word:slot:word\nfresh:[set]\nfresh:[]\nchild\n"
    b"after-stage:parent\nchild\nafter-job:parent\nrow:stdin\n",
    "operand-publication": b"ERR:2:9:old:old:old\n",
    "predicate-capture-values": b"yes:0:1:[yes]\nno:257:2:[A\0B\r]\n"
    b"empty:257:3:[]\nnegative:-257:[negative]\n",
    "predicate-capture-flow": b"while:0:1\nwhile:0:2\nstopped:3:3\n"
    b"until:0:u1\nuntil:0:u2\nready:3:u3\nor:19:4\nand:0:good\n"
    b"not:0:5\nshort:good:5\n",
    "predicate-capture-readers": b"data:true:0:output\neof:false:0:output\n"
    b"redirected:false:0:output\nuntil:false:0:output\n",
    "predicate-capture-contexts": b"scope:7:argument:slot:changed\n"
    b"nested:[7:nested:changed\ncomplete]\n11:child\nafter-stage:parent\n"
    b"11:child\nafter-job:parent\nrow:0:stdin\n",
    "predicate-capture-redirects": b"capture:257:old:7:new:slot:changed:new\n"
    b"external:9:external\nplain:middle:last:changed\nplain:257\ntrue:0\n",
    "predicate-capture-publication": b"",
    "publication": b"",
    "terminal": b"",
    "absent-handlers": b"",
    "empty-handlers": b"",
    "descriptors": b"",
    "inputs": b"<new>\n<>\ninternal argc=2 process=outside\n\xc3\xa9 bytes=2\n",
    "operations": b"negated\nshort-and\nshort-or\nfallback\nlazy-test\nelif\n"
    b"until=1\nuntil=2\n<one>\n<>\n<two>\nbits=2,7,5\nmath=2,216,-3\nlazy=0,1\n",
    "redirects": b"body\nordered\nappend\nback\n",
    "redirect-argument-order": b"ERR:2\n",
    "redirect-conditional-order": b"ERR:2\n",
    "redirect-partial-order": b"ERR:2\n",
    "tail-write": b"",
    "tail-capture": b"",
    "tail-void": b"",
    "regex": b"parameter:match\nparameter:invalid\nparameter:miss\ncaller:proved\n"
    b"groups:4:keep:ab:a:b\nmiss:4:keep\nfresh:1:a\nfresh:1:\nrepeated:3:a:a\ndispatch\ndefault\n"
    b"lazy-dispatch\nlazy-pattern\nalias:ab:a:a\nslot:5\nappended:a:a\ntext:<a>\nabsent:<>\n",
    "regex-templates": b"groups:12-ab-ab12\nmiss:abc\nempty:<>\n"
    b"computed:a0:$&:$$:a:\\\nalias:$&\nsugar:aXaX\nchain:A!A!\nN\0L\n"
    b"literal:\\q\\$`$&$1$99$'\\\nsplit:a\nbytes:\xc3\xa9\n",
    "regex-target": b"lookahead\nbackreference\ncounted\nzero:3\n",
    "pipelines": b"hello\nchild\nparent:parent:parent\nnested\ndata\nstatus=3\n"
    b"forwarded\nsuccess\nfinaltail\n",
    "pipeline-captures": b"captured:<A\0B>\nbytes=266239\nfailed:7:<data>\n",
    "pipeline-body-failure": b"body:1\ndone\nEXIT\n",
    "pipeline-argument-failure": b"argument:2\ndone\n",
    "pipeline-marks": b"seven\ndiscarded:0\nfirst:3\ninverted:1\nall-discarded\nsignal:0\nEXIT\n",
    "pipeline-mark-captures": b"captured:<A\0B>\nfailed:1:<data>\n",
    "pipeline-mark-body-failure": b"body:0\ndone\nEXIT\n",
    "pipeline-mark-argument-failure": b"argument:0\ndone\n",
    "pipeline-exec-failure": b"exec:127\n",
    "pipeline-exec-discard": b"discarded:0\n",
    "pipeline-exec-negation": b"negated:0\n",
    "pipeline-exec-order": b"first:3\n",
    "pipeline-redirects": b"status:7\nparent\n",
    "pipeline-redirect-before-arguments": b"argument:2\ndone\n",
    "pipeline-redirect-builtin-arguments": b"argument:2\ndone\n",
    "pipeline-redirect-executing-target": b"argument:2\ndone\n",
    "pipeline-redirect-function-arguments": b"argument:2\ndone\n",
    "pipeline-redirect-parent-targets": b"fallback kept empty cell absent mapped missing\nempty:<> nul:<\0>\ndone\n",
    "pipeline-redirect-order": b"caught\ndone\n",
    "pipeline-redirect-discard": b"last\ndone\n",
    "pipeline-redirect-negation": b"handled\ndone\n",
    "pipeline-redirect-capture": b"hidden:<>\nmerged:<outerr>\n",
    "readers": b"2\nstdin=helper-one\none:inner\nstdin=helper-two\ntwo:inner\n"
    b"eof:0:\nslot:2:kept:one\nhead:3:one::tail\ninverted:0::\n",
    "reader-stdin": b"first\nblank:\nread:3:nul:inside\r\nlast\neof:0:3\nfresh:2\nfresh:0\n",
    "reader-forward": b"not:1:inverted\ndata:yes:0\neof:no:0\npipe:0\n",
    "reader-redirects": b"outer-one:file\nouter-two:file\nfailed:1:file\n"
    b"read-failed:1:1\nread:2:split\nfresh:1\nfresh-failed:1:0\n",
    "reader-transfers": b"returned:9\nfirst\nreader-return:7\n"
    b"0:one:two\n1:one:two\n2:one:two\ndone:2\n",
    "reader-streaming": b"records:20000\nready\ndone\nearly:packet\nclosed:141\n",
    "reader-return-failure": b"seen:one\n",
    "reader-terminal": b"seen:one\nEXIT:9\n",
    "reader-discard-redirect": b"ERR:1:kept\n",
    "reader-read-error": b"ERR:1:kept\n",
    "reader-argument-order": b"ERR:2\n",
    "jobs": b"worker\nparent:1:0\n1:7\n1:0\ndrained:0\n1\nselector:1:0\n707\n-1\n",
    "job-pids": b"1:7\n1:9\n",
    "job-resolved-exec": b"resolved:target\n1:0\n",
    "job-nested": b"argument:local:slot\nchild:1\nparent:1:0\n",
    "job-handler": b"main\nchild\nEXIT:1:7\n",
    "job-reader-wait": b"record:1\n-1\nfinished\n",
    "job-body-failure": b"body:1:1\nEXIT\n",
    "job-argument-failure": b"argument:1:2\nEXIT\n",
    "job-redirect-failure": b"redirect:1:1\n",
    "redirect-failure": b"ERR:1\n",
    "persistent-descriptors": b"closed:1\nreserved:1\nforwarded:1\nread:input\nrestored\n",
    "persistent-rollback": b"restored\n",
    "persistent-exit": b"",
    "persistent-error": b"",
    "persistent-failure": b"ERR:1\n",
    "persistent-discard-failure": b"ERR:1\n",
    "persistent-nested": b"outside\n",
    "persistent-targets": b"outside\n",
    "persistent-target-failure": b"failed:1\ndone\n",
    "persistent-target-operand": b"ERR:2\n",
    "exec-contexts": b"before\nreplaced\n",
    "exec-failure": b"ERR:127\n",
    "exec-redirect": b"",
    "exec-setup": b"handled:1\nnegated:0\nforwarded:1\nlogical:1\nERR:1\n",
    "exec-redirect-failure": b"ERR:127\n",
    "exec-nul": b"ERR:1\n",
    "exec-children": b"job:1:7\nstage:7\nEXIT\n",
    "exec-argument-order": b"ERR:2\n",
    "err-operation": b"ERR:5\n",
    "err-exec-setup": b"ERR:5\n",
}
ENVIRONMENTS = {
    "core-lookups": {"SASH_CPP_INPUT": "value", "SASH_CPP_EMPTY": ""},
    "filesystem-paths": {"TMPDIR": "absent"},
    "lookup-names": {"SASH_CPP_INPUT": "prefix=value", "SASH_CPP_EMPTY": "", "": "blank"},
}
INPUTS = {
    "status-forwarding-readers": b"record\n",
    "redirected-results": b"record\n",
    "capture-readers": b"stdin-one\nstdin-two\n",
    "buffer-readers": b"row\nstdin-one\nstdin-two\n",
    "operand-contexts": b"stdin\n",
    "predicate-capture-readers": b"record\n",
    "predicate-capture-contexts": b"stdin\n",
    "readers": b"helper-one\nhelper-two\none\0",
    "reader-stdin": b"first\n\nnul\0inside\r\nlast",
    "reader-forward": b"inverted\none\n",
}
FILES = {
    "status-forwarding-readers": {"reader.err": b"", "second.err": b""},
    "redirected-results": {
        "integer.out": b"integer:value\n", "status.out": b"status:value\n",
        "void.out": b"void\n", "external.out": b"external", "echo.out": b"builtin\n",
        "write.out": b"joined", "noop.out": b"", "slot.out": b"token\n",
        "reader.err": b"", "capture.err": b"", "reader.out": b"status:reader\n",
        "discard-status.out": b"status:discard\n", "discard-int.out": b"integer:discard\n",
        "discard-external.out": b"discarded\n", "discard-echo.out": b"discarded-builtin\n",
        "again.out": b"",
    },
    "redirected-setup": {"early.out": b"", "late.out": None, "missing": None},
    "redirected-restoration": {"redirected.err": b""},
    "predicate-capture-redirects": {"capture.err": b"body\n", "plain.err": b"body\n"},
    "predicate-capture-publication": {"missing": None},
    "redirects": {"body.txt": b"body\n", "ordered.txt": b"ordered\nappend\n"},
    "redirect-argument-order": {"argument.out": b"keep\n"},
    "redirect-conditional-order": {"argument.out": b"keep\n"},
    "redirect-partial-order": {"argument.out": b"keep\n"},
    "pipeline-redirects": {
        "external.txt": b"external\n", "builtin.txt": b"builtin\n",
        "function.txt": b"function\n", "status.txt": b"status\n",
        "read.txt": b"external\nappend", "descriptor.txt": b"descriptor\n",
        "ordered.txt": b"stdoutstderr", "read-write.txt": b"read-write\n",
        "late-function.txt": b"function\n", "late-builtin.txt": b"builtin-late\n",
        "late-external.txt": b"external-late\n",
    },
    "pipeline-redirect-before-arguments": {"early.err": None, "early.out": None},
    "pipeline-redirect-builtin-arguments": {"early.err": None, "early.out": None},
    "pipeline-redirect-executing-target": {"late.err": None, "late.out": None},
    "pipeline-redirect-function-arguments": {"late.err": None, "late.out": None},
    "pipeline-redirect-parent-targets": {
        "parent.out": b"parent-target\n", "prefix-parent.out": b"quoted-target\n",
        "default.out": b"default-target\n",
    },
    "pipeline-redirect-order": {"first.out": b"", "later.out": None},
    "pipeline-redirect-capture": {"hidden.out": b"hidden\n"},
    "reader-redirects": {
        "input.txt": b"file\nsecond\n", "first.out": b"", "later.out": None,
        "fields.bin": b"split\0",
    },
    "reader-streaming": {"ack": b"acknowledged\n"},
    "reader-argument-order": {"reader.out": None},
    "job-pids": {"argument": b"argument\n"},
    "persistent-descriptors": {
        "input.txt": b"input\n", "descriptor.out": b"descriptor\n",
        "permanent.out": b"first\nerror\nsecond\n", "temporary.out": b"temporary\n",
        "fallback.out": None,
    },
    "persistent-rollback": {
        "prefix.out": b"", "discarded.out": b"", "later.out": None, "never.out": None,
        "kept.out": b"failed:1\nclosed:1\nnegated:0\ncontinued\ndiscard-closed:1\n",
    },
    "persistent-exit": {
        "permanent.out": b"body\nEXIT:7\n", "permanent.err": b"handler-error\n",
        "temporary.out": b"temporary\n",
    },
    "persistent-error": {"permanent.out": b"body\nERR:1\n"},
    "persistent-failure": {"prefix.out": b"", "later.out": None},
    "persistent-discard-failure": {"prefix.out": b"", "later.out": None},
    "persistent-nested": {"inner.out": b"inner\nEXIT\n", "outer.out": b""},
    "persistent-targets": {"permanent.out": b"inside\n", "unused": None},
    "persistent-target-failure": {"prefix.out": b"", "later.out": None, "unused": None},
    "persistent-target-operand": {"prefix.out": b"", "later.out": None, "unused": None},
    "exec-redirect": {"command.out": b"out\nerror\n"},
    "exec-setup": {"first.out": b"", "later.out": None, "unused": None},
    "exec-redirect-failure": {"replacement.err": b""},
    "exec-argument-order": {"argument.out": b"keep\n"},
}
NATIVE_FILES = {
    "redirect-argument-order": {"argument.out": b""},
    "redirect-partial-order": {"argument.out": b""},
    "pipeline-redirect-before-arguments": {"early.err": b"", "early.out": b""},
    "pipeline-redirect-builtin-arguments": {"early.err": b"", "early.out": b""},
    "exec-argument-order": {"argument.out": b""},
}
NATIVE_EXPECTED = {
    # Native map conversion reads dense indices, not present sparse elements.
    # Repair owner: notes/tasks/bug-map-from-sparse-array.md.
    "collection-pairs": b"pairs:7:b,old,a,one,b,two,tail\ndrop:2:one:two\n"
    b"fill:3:tail\nduplicate:2:tail\nempty-key:3:tail\nrequired:2:[]:value\n"
    b"empty:0:0:0\nbinary:v\0y:\0\nsparse:3:2::\n",
    # Native Map keys retain insertion order; C++ snapshots sort keys (DD140.07).
    "collection-keys": b"snapshot:4:prefix,z,a,\nappend:7:prefix,z,a,,a,,m\n"
    b"no-keys:7\nautomatic:b,a\nslots:before,b,a\nscratch:2:b,a\nscratch:0:\n"
    b"binary:b\0k,a\0k\n",
    # Native scalar append still lifts RHS effects before reading its left value.
    "compound-order": b"array:1:1:15:200\nmap:2:second:Lx:kept\nscalar:changedx:105\n"
    b"int-map:3:second:7:200\narithmetic:4:32:4\ntext-array:5:1:beforex:after\n",
    # Native arrays retain insertion order; C++ arrays use sorted integer keys.
    "collection-iteration": b"value:first\nvalue:changed\nvalue:new\n"
    b"number:3\nnumber:7\nargument:alpha\nargument:two words\n"
    b"erased:first\nerased:third\ninserted:first\ninserted:last\ninserted:earlier\n",
    "predicate-capture-redirects": b"capture:257:new:7:new:slot:changed:new\n"
    b"external:9:external\nplain:middle:last:changed\nplain:257\ntrue:0\n",
    "exec-setup": b"handled:1\nnegated:0\nERR:1\n",
    "operand-order": b"new T1 new\nold:T2:new\nnew/T3/new\nnew/T4/new\n"
    b"discard:5:new\nleft:right:\ninteger\n0:1:1\nnew/T6/new\ncell:kept:changed\n",
}
PID_FILES = {
    "job-pids": [
        ("wrapper-command", "wrapper-owner", False),
        ("direct-command", "direct-owner", True),
        ("prior-command", "inherited-prior", True),
        ("inherited-command", "inherited-owner", True),
    ],
    "exec-contexts": [("exec-before", "exec-after", True)],
    "exec-children": [
        ("job-before", "job-after", True),
        ("job-owner", "job-after", True),
        ("stage-before", "stage-after", True),
        ("parent", "job-after", False),
        ("parent", "stage-after", False),
    ],
}
NATIVE_REFUSALS = {"regex-target": b"SB5023"}
CASES = [
    ("collection-pairs-contexts", ["key", "value"], 0, None),
    ("collection-attests", [], 0, None),
    ("core-lookups", ["argument", ""], 0, None),
    ("collection-argv", ["one", "", "last"], 0, None),
    ("collection-iteration", ["alpha", "two words"], 0, None),
    ("directory-operands", [], 7, None),
] + [
    ("attest-convert-failure", [mode], 31, diagnostic)
    for mode, diagnostic in (
        ("standalone", b"failed the gate"), ("condition", b"failed the gate"),
        ("discard", b"failed the gate"), ("overflow", b"arithmetic overflow"),
        ("caught-overflow", b"arithmetic overflow"), ("divide", b"division by zero"))
] + [
    ("collection-pairs-failure", [mode], 31, diagnostic)
    for mode, diagnostic in (
        ("existing", b"existing-required"), ("declared", b"declared-required"),
        ("scratch", b"scratch-required"), ("slot", b"slot-required"),
        ("discard", b"discarded-required"),
        ("omitted", b"pairs: odd number of elements for map pairs"),
        ("empty", b"pairs: odd number of elements for map pairs"))
] + [
    ("compound-failure", [mode], 31, diagnostic)
    for mode, diagnostic in (
        ("scalar", None), ("array", None), ("map", None), ("effect", None),
        ("discard", None), ("condition", None), ("overflow", b"overflow"),
        ("divide", b"division by zero"), ("shift", b"shift"), ("multiply", b"overflow"),
        ("negative", b"negative"))
] + [
    ("core-required", [mode], 1, (mode + "-required").encode())
    for mode in ("scalar", "cell", "splat")
] + [
    ("core-boundaries", [mode], 1, diagnostic)
    for mode, diagnostic in (
        ("arg", b"arg"), ("arg-default", b"arg"), ("slice-start", b"slice"),
        ("slice-count", b"slice"), ("mkdtemp", b"mkdtemp"), ("getcwd", b"getcwd"),
        ("redirected", b"arg"), ("discarded", b"arg"))
] + [
    ("expression-failures", [mode], 31, diagnostic)
    for mode, diagnostic in (
        ("words", b"first-required"), ("concat", b"first-required"),
        ("arithmetic", b"overflow"), ("effect", b"first-required"),
        ("comma", b"division by zero"),
        ("call", b"first-required"), ("discard", b"first-required"),
        ("lookup-key", b"first-required"), ("lookup-default", b"first-required"))
] + [
    (name, [], 0, None)
    for name in ("readable-report", "reader-header-scratch", "readable-control",
                 "control-header-effects", "control-counted",
                 "readable-expressions", "source-names", "source-name-scopes",
                 "attest-convert-values", "attest-convert-contexts",
                 "collection-pairs", "collection-keys",
                 "compound-values", "compound-arithmetic", "compound-order", "core-substring",
                 "core-strings", "core-shapes", "collection-slices", "collection-unset",
                 "core-lists", "directory-glob", "directory-rglob", "directory-lists",
                 "directory-publication",
                 "path-values", "filesystem-tests", "filesystem-paths", "lookup-names",
                 "capture-reader-pipelines", "status-forwarding-values", "status-forwarding-readers",
                 "redirected-results", "functions", "control", "collections", "exact", "captures",
                 "capture-bodies", "capture-scopes", "capture-readers",
                 "capture-jobs", "capture-descriptors",
                 "buffer-bodies", "buffer-nesting", "buffer-scopes", "buffer-readers",
                 "operand-order", "operand-lazy", "operand-kernel", "operand-contexts",
                 "predicate-capture-values", "predicate-capture-flow",
                 "predicate-capture-readers", "predicate-capture-contexts",
                 "predicate-capture-redirects",
                 "slurp-values", "slurp-contexts",
                 "regex", "regex-templates", "regex-target", "pipelines", "pipeline-captures",
                 "pipeline-marks", "pipeline-mark-captures", "pipeline-redirects",
                 "pipeline-redirect-parent-targets", "pipeline-redirect-capture",
                 "readers", "reader-stdin", "reader-forward", "reader-redirects",
                 "reader-transfers", "reader-streaming", "jobs", "job-pids", "job-resolved-exec",
                 "job-nested", "job-handler", "job-reader-wait",
                 "persistent-descriptors", "persistent-rollback", "persistent-nested",
                 "persistent-targets", "persistent-target-failure")
] + [
    ("status-forwarding-barriers", ["body"], 31, b"/usr/bin/false: command failed (exit 1)"),
    ("status-forwarding-barriers", ["operand"], 31, b"division by zero"),
    ("status-forwarding-barriers", ["capture"], 31, b"/usr/bin/false: command failed (exit 1)"),
    ("redirected-setup", ["condition"], 0, None),
    ("redirected-setup", ["forward-function"], 0, None),
    ("redirected-setup", ["forward-external"], 0, None),
    ("redirected-setup", ["discard-function"], 31, b"missing/file: No such file or directory"),
    ("redirected-setup", ["discard-external"], 31, b"missing/file: No such file or directory"),
    ("redirected-setup", ["discard-int"], 31, b"missing/file: No such file or directory"),
    ("redirected-setup", ["forward-int"], 31, b"missing/file: No such file or directory"),
    ("redirected-setup", ["forward-void"], 31, b"missing/file: No such file or directory"),
    ("redirected-barriers", ["body"], 31, b"/usr/bin/false: command failed (exit 1)"),
    ("redirected-barriers", ["operand"], 31, b"division by zero"),
    ("redirected-restoration", ["condition"], 0, None),
    ("redirected-restoration", ["forward"], 0, None),
    ("slurp-publication", ["complete"], 0, None),
    ("slurp-publication", ["missing"], 31, b"cannot read file"),
    ("slurp-publication", ["directory"], 31, b"Is a directory"),
    ("slurp-publication", ["nul"], 31, b"Invalid argument"),
    ("slurp-publication", ["condition"], 31, b"cannot read file"),
    ("slurp-publication", ["discard"], 31, b"cannot read file"),
    ("slurp-publication", ["operand"], 31, b"division by zero"),
    ("persistent-exit", [], 7, None),
    ("persistent-error", [], 31, None),
    ("persistent-failure", [], 31, b"missing/file: No such file or directory"),
    ("persistent-discard-failure", [], 31, b"missing/file: No such file or directory"),
    ("persistent-target-operand", [], 31, b"division by zero"),
    ("redirect-argument-order", [], 31, b"division by zero"),
    ("redirect-conditional-order", [], 31, b"division by zero"),
    ("redirect-partial-order", [], 31, b"arithmetic overflow"),
    ("job-body-failure", [], 0, b"/usr/bin/false: command failed (exit 1)"),
    ("job-argument-failure", [], 0, b"division by zero"),
    ("job-redirect-failure", [], 0, b"missing/file: No such file or directory"),
    ("redirect-failure", [], 31, b"missing/file: No such file or directory"),
    ("reader-return-failure", [], 7, b"/bin/sh: command failed (exit 7)"),
    ("reader-terminal", [], 9, None),
    ("reader-discard-redirect", [], 1, b"missing/file: No such file or directory"),
    ("reader-read-error", [], 1, b"read NUL records: Bad file descriptor"),
    ("reader-argument-order", [], 31, b"division by zero"),
    ("pipeline-body-failure", [], 0, b"/usr/bin/false: command failed (exit 1)"),
    ("pipeline-argument-failure", [], 0, b"division by zero"),
    ("pipeline-mark-body-failure", [], 0, b"/usr/bin/false: command failed (exit 1)"),
    ("pipeline-mark-argument-failure", [], 0, b"division by zero"),
    ("pipeline-exec-failure", [], 0, b"No such file or directory"),
    ("pipeline-exec-discard", [], 0, b"No such file or directory"),
    ("pipeline-exec-negation", [], 0, b"No such file or directory"),
    ("pipeline-exec-order", [], 0, b"No such file or directory"),
    ("pipeline-redirect-before-arguments", [], 0, b"division by zero"),
    ("pipeline-redirect-builtin-arguments", [], 0, b"division by zero"),
    ("pipeline-redirect-executing-target", [], 0, b"division by zero"),
    ("pipeline-redirect-function-arguments", [], 0, b"division by zero"),
    ("pipeline-redirect-order", [], 0, None),
    ("pipeline-redirect-discard", [], 0, None),
    ("pipeline-redirect-negation", [], 0, None),
    ("publication", [], 17, b"/bin/sh: command failed (exit 7)"),
    ("terminal", [], 19, None),
    ("terminal", ["fail-zero"], 23, None),
    ("terminal", ["fail-default"], 24, None),
    ("terminal", ["exit-failure"], 27, None),
    ("absent-handlers", [], 7, None),
    ("empty-handlers", [], 7, None),
    ("descriptors", [], 31, b"Bad file descriptor"),
    ("inputs", ["outside"], 0, None),
    ("operations", [], 0, None),
    ("redirects", [], 0, None),
    ("tail-write", [], 7, None),
    ("tail-capture", [], 42, None),
    ("tail-void", [], 7, None),
] + [
    ("exec-contexts", [route], 7, None)
    for route in ("main", "function", "integer", "exit", "err")
] + [
    ("exec-failure", [route], 127 if route == "err" else 31, b"No such file or directory")
    for route in ("main", "function", "integer", "exit", "err", "condition", "discard")
] + [
    ("exec-nul", [route], 31, b"contains NUL")
    for route in ("main", "stage", "job")
] + [
    ("exec-redirect", [], 7, None),
    ("exec-setup", [], 31, b"missing/file: No such file or directory"),
    ("exec-redirect-failure", [], 31, b"No such file or directory"),
    ("exec-children", [], 0, None),
    ("exec-argument-order", [], 31, b"division by zero"),
    ("err-operation", [], 1, b"/usr/bin/false: command failed (exit 1)"),
    ("err-exec-setup", [], 1, b"missing/file: No such file or directory"),
    ("capture-function-failure", [], 31, b"/usr/bin/false: command failed (exit 1)"),
    ("capture-publication", ["abort"], 31, b"/usr/bin/false: command failed (exit 1)"),
    ("capture-publication", ["exit"], 7, None),
    ("capture-publication", ["fail"], 31, None),
    ("capture-publication", ["complete"], 0, None),
    ("capture-publication", ["redirect"], 31, b"missing/file: No such file or directory"),
    ("buffer-publication", ["abort"], 31, b"division by zero"),
    ("buffer-publication", ["exit"], 7, None),
    ("buffer-publication", ["fail"], 31, None),
    ("buffer-publication", ["complete"], 0, None),
] + [
    ("operand-publication", [route], 31, b"division by zero")
    for route in ("scalar", "cell", "array")
] + [
    ("operand-publication", [route], 31, b"/usr/bin/false: command failed (exit 1)")
    for route in ("condition", "discard", "logical")
] + [
    ("operand-publication", ["kernel"], 31, b"/bin/sh: command failed (exit 7)"),
    ("predicate-capture-publication", ["body"], 31, b"/usr/bin/false: command failed (exit 1)"),
    ("predicate-capture-publication", ["operand"], 31, b"division by zero"),
    ("predicate-capture-publication", ["setup"], 0, None),
    ("predicate-capture-publication", ["fail"], 31, None),
    ("predicate-capture-publication", ["complete"], 0, None),
]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def save_json(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n")


def run(command, prefix, *, data=None, limit=30, **options):
    result = subprocess.run(
        [str(arg) for arg in command], input=data, capture_output=True,
        timeout=limit, **options
    )
    Path(str(prefix) + ".out").write_bytes(result.stdout)
    Path(str(prefix) + ".err").write_bytes(result.stderr)
    save_json(Path(str(prefix) + ".result.json"), {
        "command": [str(arg) for arg in command],
        "returncode": result.returncode,
    })
    return result


def succeeded(result, label):
    require(
        result.returncode == 0,
        f"{label}: exit {result.returncode}: {result.stderr.decode(errors='replace')}",
    )


def check_result(name, args, expected_status, diagnostic, result, *, native=False):
    label = name + (":" + args[0] if args else "")
    native_redirect_gap = native and (
        (name == "redirected-setup" and args == ["forward-external"])
        or (name == "predicate-capture-publication" and args == ["setup"]))
    if native_redirect_gap:
        expected_status = 31
        diagnostic = b"missing/file: No such file or directory"
    if native and name == "compound-failure" and args == ["negative"]:
        # DD140.07 rejects negative C++ indices; native accepts the negative-key write.
        expected_status = 0
        diagnostic = None
    if native and name == "expression-failures" and args == ["comma"]:
        # Native drops the unused division; C++ must still evaluate every operand.
        # Repair owner: notes/tasks/q-capture-hoisting-order.md.
        expected_status = 0
        diagnostic = None
    require(result.returncode == expected_status,
            f"{label}: status {result.returncode}, expected {expected_status}")
    output = result.stdout
    if native and name == "collections":
        lines = output.splitlines(keepends=True)
        require(len(lines) == 11, f"{label}: incomplete native collection output")
        lines[5:8] = sorted(lines[5:8])
        lines[9:11] = sorted(lines[9:11])
        output = b"".join(lines)
    expected_output = NATIVE_EXPECTED.get(name, EXPECTED[name]) if native else EXPECTED[name]
    if native and name == "expression-failures" and args == ["effect"]:
        # Native hoists the later capture before the earlier required-value check.
        # Repair owner: notes/tasks/q-capture-hoisting-order.md.
        expected_output = b"ERR:9:old\n"
    if native and name == "expression-failures" and args == ["comma"]:
        expected_output = b"unreachable\n"
    if name == "attest-convert-failure":
        if args == ["overflow"]:
            expected_output = b"ERR:2:77:9223372036854775807\n"
        elif args == ["caught-overflow"]:
            expected_output = b"ERR:2:0:9223372036854775807\n"
        elif args == ["divide"]:
            expected_output = b"ERR:2:0:3\n"
    if name == "collection-pairs-failure" and args == ["scratch"]:
        expected_output = b"ERR:1:1:kept:0:0:1:3\n"
    if name == "compound-failure":
        if native and args == ["negative"]:
            expected_output = (
                b"unreachable-success\nunreachable-completion\ncompleted:7:2:9\n")
        elif args == ["effect"]:
            expected_output = b"ERR:5:7:old:9223372036854775807:1:1:1:changed:1:9\n"
        elif args[0] in ("overflow", "divide", "shift", "multiply", "negative"):
            expected_output = (
                b"ERR:2:0:old:9223372036854775807:1:1:1:kept:1:9\n")
    if name == "core-boundaries" and args[0] in ("arg-default", "slice-start", "discarded"):
        expected_output = b"ERR:1:old:1:kept:1\n"
    if name == "redirected-setup":
        if args == ["condition"]:
            expected_output = b"external:1:0\npredicate:1:0\nnegated:0:0\n"
        elif args[0].startswith("forward-") and expected_status == 0:
            expected_output = b"handled:1:0\n"
    if name == "redirected-barriers" and args == ["operand"]:
        expected_output = b"ERR:2:5\n"
    if name == "status-forwarding-barriers" and args == ["operand"]:
        expected_output = b"ERR:2:7:old\n"
    if name in ("capture-publication", "buffer-publication"):
        expected_output = {
            "abort": b"ERR:2:9:old\n" if name == "buffer-publication" else b"ERR:1:9:old\n",
            "exit": b"EXIT:7:9:old\n",
            "fail": b"ERR:5:9:old\n",
            "complete": b"published:unpublished\nEXIT:0:9:unpublished\n",
            "redirect": b"ERR:1:9:old\n",
        }[args[0]]
    if name == "operand-publication":
        if args[0] == "kernel":
            expected_output = b"ERR:7:0:old:old:old\n"
        elif args[0] in ("condition", "discard", "logical"):
            expected_output = b"ERR:1:9:old:old:old\n"
    if name == "predicate-capture-publication":
        expected_output = {
            "body": b"ERR:1:9:old\n",
            "operand": b"ERR:2:5:old\n",
            "setup": b"ERR:1:0:old\n" if native else b"setup:false:1::0\ndone\n",
            "fail": b"ERR:0:9:old\n",
            "complete": b"false:257:unpublished:9\ndone\n",
        }[args[0]]
    if name == "slurp-publication":
        if args[0] == "complete":
            expected_output = b"published:1:data\0tail\r\n"
        elif args[0] == "operand":
            expected_output = b"ERR:2:1:old\n"
    require(output == expected_output,
            f"{label}: wrong stdout: {result.stdout!r}")
    if native and name == "reader-read-error":
        diagnostic = b"sash: read failed"
    if native and name == "exec-nul":
        diagnostic = b"contains a NUL byte"
    if diagnostic is None:
        require(result.stderr == b"", f"{label}: unexpected stderr: {result.stderr!r}")
    else:
        require(
            result.stderr.count(b"\n") == 1
            and result.stderr.endswith(b"\n")
            and diagnostic in result.stderr,
            f"{label}: wrong diagnostic: {result.stderr!r}",
        )


def check_timestamps(expected, label):
    for path, timestamps in expected.items():
        observed = path.stat()
        require((observed.st_atime_ns, observed.st_mtime_ns) == timestamps,
                f"{label}: timestamp preconditions failed for {path.name}")


def execute(binaries, *, native=False):
    require(set(EXPECTED) == {name for name, *_ in CASES},
            "generated source/execution inventories disagree")
    observations = []
    for name, args, status, diagnostic in CASES:
        if native and name in NATIVE_REFUSALS:
            continue
        label = name + ("-" + args[0] if args else "")
        work = binaries / (label + ".work")
        work.mkdir(exist_ok=True)
        with ExitStack() as fixtures:
            timestamps = {}
            if name == "filesystem-tests":
                # Closing newly created files can trigger asynchronous atime changes.
                for filename, modified in (("old", 1577836800), ("newer", 1577836860)):
                    path = work / filename
                    fixtures.enter_context(path.open("wb"))
                    timestamps[path] = (1577836800 * 1_000_000_000,
                                        modified * 1_000_000_000)
                    os.utime(path, ns=timestamps[path])
            check_timestamps(timestamps, label)
            result = run([binaries / name, *args], binaries / (label + ".run"),
                         limit=10, cwd=work, data=INPUTS.get(name, b""),
                         env=ENVIRONMENTS.get(name))
            check_timestamps(timestamps, label)
        check_result(name, args, status, diagnostic, result, native=native)
        files = NATIVE_FILES.get(name, FILES.get(name, {})) if native else FILES.get(name, {})
        if name == "redirected-barriers":
            files = {"called.out": None if args == ["operand"] else b"inside:plain\n"}
        for filename, contents in files.items():
            path = work / filename
            if contents is None:
                require(not path.exists(), f"{label}: unexpected file {filename}")
            else:
                require(path.read_bytes() == contents, f"{label}: wrong file {filename}")
        if name == "persistent-error":
            errors = (work / "permanent.err").read_bytes().splitlines()
            require(len(errors) == 2 and b"close: 100" in errors[0]
                    and errors[0].endswith(b"Bad file descriptor")
                    and errors[1] == b"restored-error",
                    f"{label}: diagnostics/ERR did not follow persistent stderr: {errors!r}")
        for command, owner, equal in PID_FILES.get(name, []):
            command_pid = int((work / command).read_text())
            owner_pid = int((work / owner).read_text())
            require(command_pid > 0 and owner_pid > 0 and
                    (command_pid == owner_pid) == equal,
                    f"{label}: wrong PID relationship for {command}/{owner}")
        observations.append({
            "fixture": name, "args": args, "status": result.returncode,
            "stdout_base64": base64.b64encode(result.stdout).decode(),
            "stderr_base64": base64.b64encode(result.stderr).decode(),
        })
    save_json(binaries / "execution.json", observations)
    print(f"{'native shared-contract' if native else 'generated C++'}: {len(observations)} cases")


def runtime_sources():
    return {
        str(path.relative_to(ROOT)): digest(path)
        for directory in (ROOT / "include", ROOT / "src")
        for path in sorted(directory.rglob("*"))
        if path.suffix in (".hpp", ".cpp")
    }


def generate(options):
    corpus = options.corpus.resolve()
    corpus.mkdir(parents=True, exist_ok=True)
    save_json(corpus / "manifest.json", {"state": "generating"})
    native = corpus / "native"
    native.mkdir(exist_ok=True)
    sources = {}
    with tempfile.TemporaryDirectory(prefix="sash-cpp-exec-", dir="/tmp") as temporary:
        executable = Path(temporary) / "command with space"
        # Current native exec targets must be bare literals, not quoted words.
        replacement = Path(temporary) / "replacement"
        for target in (executable, replacement):
            target.write_bytes(b"#!/bin/sh\nexit 0\n")
            target.chmod(0o700)
        # Resolve a real owned executable, then remove it before either backend runs.
        word = "$'" + "".join(f"\\x{byte:02x}" for byte in os.fsencode(executable)) + "'"
        for name in EXPECTED:
            source = corpus / (name + ".sb")
            source.write_bytes((SOURCES / (name + ".sb")).read_bytes()
                               .replace(b"@EXEC_TARGET@", word.encode("ascii"))
                               .replace(b"@EXEC_PROGRAM@", os.fsencode(replacement)))
            ir = run([options.sash, source, "--emit-ir", "--skip-regex-validation"],
                     corpus / (name + ".produce"))
            succeeded(ir, f"{name}: checked JSON producer")
            document = json.loads(ir.stdout)
            require(document["ir_version"] == WIRE_VERSION, f"{name}: unexpected producer version")
            require(
                document["validation"]["source_taint"] == "enforced"
                and document["validation"]["ssa_taint"] == "enforced",
                f"{name}: validation was bypassed",
            )
            (corpus / (name + ".json")).write_bytes(ir.stdout)
            consumer = [options.consumer, "--regex-validator", options.regex_validator]
            checked = run([*consumer, "--check", "-"], corpus / (name + ".check"),
                          data=ir.stdout)
            succeeded(checked, f"{name}: consumer check")
            require(not checked.stdout and not checked.stderr, f"{name}: --check published output")
            translated = run([*consumer, "-"], corpus / (name + ".translate"),
                             data=ir.stdout)
            succeeded(translated, f"{name}: consumer")
            require(translated.stdout and not translated.stderr, f"{name}: incomplete translation")
            (corpus / (name + ".cpp")).write_bytes(translated.stdout)
            compiled = run(
                [options.sash, source, "--runtime-lib=" + str(options.native_runtime),
                 "-o", native / name],
                corpus / (name + ".native-build"), limit=60,
            )
            if name in NATIVE_REFUSALS:
                require(compiled.returncode != 0 and NATIVE_REFUSALS[name] in compiled.stderr,
                        f"{name}: expected native dialect refusal: {compiled.stderr!r}")
            else:
                succeeded(compiled, f"{name}: native preservation build")
            sources[name] = {
                suffix: digest(corpus / (name + "." + suffix))
                for suffix in ("sb", "json", "cpp")
            }
    execute(native, native=True)
    save_json(corpus / "manifest.json", {
        "state": "complete", "wire_version": WIRE_VERSION,
        "compiler_sha256": digest(options.sash),
        "native_runtime_sha256": digest(options.native_runtime),
        "consumer_sha256": digest(options.consumer),
        "regex_validator_sha256": digest(options.regex_validator),
        "native_dialect_refusals": {name: code.decode() for name, code in NATIVE_REFUSALS.items()},
        "harness_sha256": digest(__file__),
        "runtime_sources": runtime_sources(),
        "fixtures": sources,
    })
    print(f"frozen source/JSON/C++ corpus: {corpus}")


def replay(options):
    corpus = options.corpus.resolve()
    manifest = json.loads((corpus / "manifest.json").read_text())
    require(manifest["state"] == "complete", "generation did not finish")
    require(manifest["harness_sha256"] == digest(__file__), "acceptance harness changed")
    require(manifest["runtime_sources"] == runtime_sources(), "runtime source changed")
    require(set(manifest["fixtures"]) == set(EXPECTED), "fixture inventory differs")
    for name, hashes in manifest["fixtures"].items():
        for suffix, expected in hashes.items():
            require(digest(corpus / (name + "." + suffix)) == expected,
                    f"{name}.{suffix}: frozen input changed")
    binaries = options.build.resolve()
    binaries.mkdir(parents=True, exist_ok=True)
    command = shlex.split(options.cxx)
    require(command, "CXX is empty")
    version = run([*command, "--version"], binaries / "toolchain")
    succeeded(version, "C++ toolchain identity")
    for name in EXPECTED:
        result = run([
            *command, "-std=c++17", "-Wall", "-Wextra", "-Wpedantic", "-Werror",
            *shlex.split(options.flags), "-I" + str(ROOT / "include"),
            corpus / (name + ".cpp"), options.runtime, "-o", binaries / name,
        ], binaries / (name + ".compile"), limit=60)
        succeeded(result, f"{name}: C++17 compilation")
    execute(binaries)
    save_json(binaries / "acceptance.json", {
        "platform": platform.platform(),
        "toolchain": version.stdout.decode(errors="replace"),
        "runtime_sha256": digest(options.runtime),
        "manifest_sha256": digest(corpus / "manifest.json"),
        "executables": {name: digest(binaries / name) for name in EXPECTED},
        "cases": len(CASES),
    })


def validator(options):
    build = options.build.resolve()
    build.mkdir(parents=True, exist_ok=True)
    for name, data, status in (
        ("empty", b"", 0),
        ("malformed", b"[", 1),
        ("complete-input", b"a" * 4096 + b"[", 1),
    ):
        result = run([options.helper], build / name, data=data)
        require(result.returncode == status and not result.stdout
                and bool(result.stderr) == (status != 0),
                f"validator {name}: unexpected result {result.returncode}: {result.stderr!r}")
    with open(os.devnull, "wb") as unreadable:
        result = run([options.helper], build / "read-error", stdin=unreadable)
    require(result.returncode == 2 and not result.stdout
            and result.stderr == b"regex validator: failed to read pattern\n",
            f"validator read error: unexpected result {result.returncode}: {result.stderr!r}")
    save_json(build / "acceptance.json", {
        "helper_sha256": digest(options.helper),
        "cases": 4,
    })
    print("regex validator I/O: 4 cases")


def capture_storage_call(syscall, line):
    return (("sash-capture" in line or "sash-cpp-capture" in line)
            and (syscall != "dup2" or ", 1</memfd:sash-" in line))


def capture_faults(options):
    require(platform.system() == "Linux", "capture faults require Linux strace injection")
    build = options.build.resolve()
    build.mkdir(parents=True, exist_ok=True)
    program = options.program.resolve()
    baseline_trace = build / "baseline.trace"
    trace = ["strace", "-qq", "-yy", "-e", "trace=memfd_create,dup2,lseek,read"]
    baseline = run([*trace, "-o", baseline_trace, program, "complete"], build / "baseline")
    check_result("capture-publication", ["complete"], 0, None, baseline)
    lines = baseline_trace.read_text().splitlines()
    cases = []
    for syscall, effect, completed in (
        ("memfd_create", "EMFILE", 0), ("dup2", "EIO", 9), ("lseek", "EIO", 9),
        ("read", "EIO", 9), ("read", "EINTR", 9),
    ):
        calls = [line for line in lines if line.startswith(syscall + "(")]
        sites = [(number, line) for number, line in enumerate(calls, 1)
                 if capture_storage_call(syscall, line)]
        require(sites, f"{syscall}: baseline did not reach capture storage")
        if syscall == "dup2":
            require(len(sites) == 1, "dup2: expected one capture restoration")
        number, _ = sites[0]
        name = syscall + "-" + effect
        injected_trace = build / (name + ".trace")
        result = run([
            *trace, "-e", f"inject={syscall}:error={effect}:when={number}",
            "-o", injected_trace, program, "complete",
        ], build / name)
        injected = [line for line in injected_trace.read_text().splitlines()
                    if "(INJECTED)" in line]
        require(len(injected) == 1 and injected[0].startswith(syscall + "(")
                and effect in injected[0]
                and capture_storage_call(syscall, injected[0]),
                f"{name}: injection missed the actual capture storage operation")
        if effect == "EINTR":
            check_result("capture-publication", ["complete"], 0, None, result)
        else:
            reason = b"Too many open files" if effect == "EMFILE" else b"Input/output error"
            diagnostic_ok = result.stderr.endswith(reason + b"\n")
            if options.native and syscall == "read":
                diagnostic_ok = result.stderr == b"sash: read failed\n"
            require(result.returncode == 31
                    and result.stdout == f"ERR:1:{completed}:old\n".encode()
                    and result.stderr.count(b"\n") == 1
                    and diagnostic_ok,
                    f"{name}: wrong failure/publication state: "
                    f"{result.returncode}, {result.stdout!r}, {result.stderr!r}")
        cases.append({"syscall": syscall, "effect": effect, "occurrence": number})
    buffer_program = options.buffer_program.resolve()
    buffer_trace = build / "buffer-storage.trace"
    buffered = run([
        *trace, "-e", "inject=memfd_create:error=EMFILE:when=1+",
        "-o", buffer_trace, buffer_program,
    ], build / "buffer-storage")
    require(not any(line.startswith("memfd_create(")
                    for line in buffer_trace.read_text().splitlines()),
            "compiler-managed buffer capture attempted kernel storage")
    check_result("buffer-bodies", [], 0, None, buffered)
    save_json(build / "acceptance.json", {
        "program_sha256": digest(program), "native": options.native, "cases": cases,
        "buffer_program_sha256": digest(buffer_program), "buffer_storage_calls": 0,
    })
    print(f"generated capture I/O faults: {len(cases)} cases; buffer storage guard: 1")


def slurp_file_call(syscall, line):
    if syscall == "openat":
        return '"content", O_RDONLY|O_CLOEXEC)' in line
    return "/content>" in line


def slurp_faults(options):
    require(platform.system() == "Linux", "file-read faults require Linux strace injection")
    build = options.build.resolve()
    build.mkdir(parents=True, exist_ok=True)
    program = options.program.resolve()
    baseline_trace = build / "baseline.trace"
    trace = ["strace", "-qq", "-yy", "-e",
             "trace=openat,read,close,clone,fork,vfork,execve,pipe,pipe2"]
    baseline = run([*trace, "-o", baseline_trace, program, "complete"],
                   build / "baseline", cwd=build)
    check_result("slurp-publication", ["complete"], 0, None, baseline)
    lines = baseline_trace.read_text().splitlines()
    require(sum(line.startswith("execve(") for line in lines) == 1
            and not any(line.startswith(("clone(", "fork(", "vfork(", "pipe(", "pipe2("))
                        for line in lines),
            "whole-file reads must not launch a command or construct a pipeline")
    cases = []
    for syscall, effect, occurrence in (
        ("openat", "EIO", 0), ("openat", "EINTR", 0),
        ("read", "EIO", 0), ("read", "EIO", 1),
        ("read", "EINTR", 0), ("read", "EINTR", 1),
        ("close", "EIO", 0),
    ):
        calls = [line for line in lines if line.startswith(syscall + "(")]
        sites = [(number, line) for number, line in enumerate(calls, 1)
                 if slurp_file_call(syscall, line)]
        require(len(sites) > occurrence, f"{syscall}: missing whole-file operation")
        number, _ = sites[-1 if syscall == "close" else occurrence]
        name = f"{syscall}-{occurrence}-{effect}"
        injected_trace = build / (name + ".trace")
        result = run([
            *trace, "-e", f"inject={syscall}:error={effect}:when={number}",
            "-o", injected_trace, program, "complete",
        ], build / name, cwd=build)
        actual = injected_trace.read_text().splitlines()
        injected = [line for line in actual if "(INJECTED)" in line]
        require(len(injected) == 1 and injected[0].startswith(syscall + "(")
                and effect in injected[0] and slurp_file_call(syscall, injected[0]),
                f"{name}: injection missed the whole-file operation")
        if effect == "EINTR":
            check_result("slurp-publication", ["complete"], 0, None, result)
        else:
            check_result("slurp-publication", ["missing"], 31, b"Input/output error", result)
        if syscall == "close":
            opened = next(index for index, line in enumerate(actual)
                          if line.startswith("openat(") and slurp_file_call("openat", line))
            require(sum(line.startswith("close(") and slurp_file_call("close", line)
                        for line in actual[opened:]) == 1,
                    "a failed close must neither publish nor retry the released descriptor")
        if syscall == "read" and occurrence == 1:
            earlier = actual[:actual.index(injected[0])]
            require(any(line.startswith("read(") and slurp_file_call("read", line)
                        and line.endswith(" = 12") for line in earlier),
                    "late read fault did not follow the complete data prefix")
        cases.append({"syscall": syscall, "effect": effect, "occurrence": number})
    save_json(build / "acceptance.json", {"program_sha256": digest(program), "cases": cases})
    print(f"generated whole-file I/O faults: {len(cases)} cases; no-process guard: 1")


def redirect_faults(options):
    require(platform.system() == "Linux", "redirect faults require Linux strace injection")
    build = options.build.resolve()
    build.mkdir(parents=True, exist_ok=True)
    program = options.program.resolve()
    trace = ["strace", "-qq", "-yy", "-e", "trace=dup2"]
    cases = []
    for route in ("condition", "forward"):
        baseline_trace = build / (route + ".baseline.trace")
        baseline = run([*trace, "-o", baseline_trace, program, route],
                       build / (route + ".baseline"), cwd=build)
        check_result("redirected-restoration", [route], 0, None, baseline)
        calls = [line for line in baseline_trace.read_text().splitlines()
                 if line.startswith("dup2(")]
        sites = [number for number, line in enumerate(calls, 1)
                 if ", 2<" in line and line.split(", 2<", 1)[1].startswith(
                     str(build / "redirected.err") + ">")]
        require(len(sites) == 1, f"{route}: expected exactly one stderr restoration")
        injected_trace = build / (route + ".trace")
        result = run([
            *trace, "-e", f"inject=dup2:error=EIO:when={sites[0]}",
            "-o", injected_trace, program, route,
        ], build / route, cwd=build)
        injected = [line for line in injected_trace.read_text().splitlines()
                    if "(INJECTED)" in line]
        require(len(injected) == 1 and "EIO" in injected[0]
                and f", 2<{build / 'redirected.err'}>" in injected[0],
                f"{route}: injection missed the actual redirect restoration")
        require(result.returncode == 0 and not result.stderr
                and result.stdout == b"inside\nhandled:false:1:9\n",
                f"{route}: restoration failure did not replace the completed result: "
                f"{result.returncode}, {result.stdout!r}, {result.stderr!r}")
        require((build / "redirected.err").read_bytes() == b"",
                f"{route}: a handled restoration failure emitted a diagnostic")
        cases.append({"route": route, "occurrence": sites[0]})
    save_json(build / "acceptance.json", {"program_sha256": digest(program), "cases": cases})
    print(f"generated redirect restoration faults: {len(cases)} cases")


def arguments():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    generation = commands.add_parser("generate")
    generation.add_argument("--corpus", type=Path, required=True)
    generation.add_argument("--sash", type=Path, required=True)
    generation.add_argument("--native-runtime", type=Path, required=True)
    generation.add_argument("--consumer", type=Path, required=True)
    generation.add_argument("--regex-validator", type=Path, required=True)
    execution = commands.add_parser("replay")
    execution.add_argument("--corpus", type=Path, required=True)
    execution.add_argument("--build", type=Path, required=True)
    execution.add_argument("--runtime", type=Path, required=True)
    execution.add_argument("--cxx", default=os.environ.get("CXX", "c++"))
    execution.add_argument("--flags", default="")
    helper = commands.add_parser("validator")
    helper.add_argument("--build", type=Path, required=True)
    helper.add_argument("--helper", type=Path, required=True)
    faults = commands.add_parser("capture-faults")
    faults.add_argument("--build", type=Path, required=True)
    faults.add_argument("--program", type=Path, required=True)
    faults.add_argument("--buffer-program", type=Path, required=True)
    faults.add_argument("--native", action="store_true")
    slurp = commands.add_parser("slurp-faults")
    slurp.add_argument("--build", type=Path, required=True)
    slurp.add_argument("--program", type=Path, required=True)
    redirects = commands.add_parser("redirect-faults")
    redirects.add_argument("--build", type=Path, required=True)
    redirects.add_argument("--program", type=Path, required=True)
    return parser.parse_args()


if __name__ == "__main__":
    try:
        args = arguments()
        if args.action == "generate":
            generate(args)
        elif args.action == "validator":
            validator(args)
        elif args.action == "capture-faults":
            capture_faults(args)
        elif args.action == "slurp-faults":
            slurp_faults(args)
        elif args.action == "redirect-faults":
            redirect_faults(args)
        else:
            replay(args)
    except (OSError, ValueError, subprocess.TimeoutExpired) as error:
        print(f"generated acceptance: {error}", file=sys.stderr)
        sys.exit(1)
