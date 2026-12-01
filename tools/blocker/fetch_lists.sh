#!/bin/sh
B=https://raw.githubusercontent.com/uBlockOrigin/uAssets/master/filters
for f in filters privacy badware unbreak; do curl -sSf -o $f.txt $B/$f.txt; done
curl -sSf -o easylist.txt https://easylist.to/easylist/easylist.txt
curl -sSf -o easyprivacy.txt https://easylist.to/easylist/easyprivacy.txt
