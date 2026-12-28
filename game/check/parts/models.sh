# The car's model: good, damaged, for other wheels, missing, and one that the graphics card doesn't take

# Which bodies the car got with F5, in turn.
bodies() { sed -n "s/^The car's body is //p" "$out/$1" | tr '\n' ' '; }
mkdir -p "$out/no-content"
cp content/cars/roadster.car "$out/test.car"
cp content/cars/roadster.model "$out/test.model"
start models 60 --plane --script models --car "$out/test.car" --content "$out/no-content" --frames 1080
sleep 1
head -c 100000 content/cars/roadster.model > "$out/test.model"
await models "^The car's body is " 1
cp content/cars/roadster.model "$out/test.model"
sed -i 's/^track *= 1.48.*/track = 1.40/' "$out/test.car"
await models "^The car's body is " 2
cp content/cars/roadster.car "$out/test.car"
await models "^The car's body is " 3
rm "$out/test.model"
await models "^The car's body is " 4
cp content/cars/roadster.model "$out/test.model"
finish models 16500
[ "$(bodies models)" = "test.model made up test.model made up test.model " ] || late "the bodies were: $(bodies models)"
for text in "test.model can't be used: .*cut off" "test.model doesn't fit .*front wheel's" "test.car has no model"; do
    [ "$(grep -c "$text" "$out/models.err")" = 1 ] || late "the log doesn't say once: $text"
done
# As many as one car has, so none was left behind.
grep -qx "body: test.model, 28 meshes of cars" "$out/models" || late "there is another body, or old meshes are left"

# The model from before doesn't stay either if the car has other wheels since.
start tuned 30 --plane --script models --car "$out/test.car" --content "$out/no-content" --frames 300
head -c 100000 content/cars/roadster.model > "$out/test.model"
sed -i 's/^track *= 1.48.*/track = 1.40/' "$out/test.car"
finish tuned 4000
[ "$(bodies tuned)" = "made up " ] || late "a car with other wheels got the body: $(bodies tuned)"
cp content/cars/roadster.car "$out/test.car"
cp content/cars/roadster.model "$out/test.model"

# The old car stays, and none of the new one's meshes.
start upload 60 --plane --script models --fast --car "$out/test.car" --fail-upload 7 --frames 420
finish upload 6000
[ "$(grep -c "the old car stays: .*graphics card" "$out/upload.err")" = 2 ] || late "an upload that fails isn't told"
[ "$(grep -c "^Reload" "$out/upload")" = 0 ] || fail "the simulation took a car that the graphics card didn't"
grep -qx "body: test.model, 28 meshes of cars" "$out/upload" || fail "a failed upload left meshes behind"

# At the start, there is no model from before. One that is common to all cars is beside the content's.
echo nonsense > "$out/test.model"
start damaged 30 --plane --script drive --car "$out/test.car" --frames 60
finish damaged 500
grep -qx "body: made up, 10 meshes of cars" "$out/damaged" || fail "a damaged model doesn't give the made-up body"
# Far too large a file isn't read.
truncate -s 30000000 "$out/test.model"
start huge 30 --plane --script drive --car "$out/test.car" --frames 60
finish huge 500
grep -qx "body: made up, 10 meshes of cars" "$out/huge" || fail "a huge model doesn't give the made-up body"
grep -q "test.model can't be used: it has 30000000 bytes" "$out/huge.err" || fail "the log doesn't say that the model is too large"
rm "$out/test.model"
start common 30 --plane --script drive --car "$out/test.car" --frames 60
finish common 500
grep -qx "body: roadster.model, 28 meshes of cars" "$out/common" || fail "the car didn't get the common model"
