return mutate(function(timestamp)
    local topic, group = ARGV[5], ARGV[6]
    local data = group_guard(group)
    if not data then return {'ok', 0, 0} end
    local _, groups, terminal = topic_keys(topic)
    if call('SISMEMBER', groups, group) ~= 1 then error('group binding corrupt') end
    local ready, state, done, dead = group_keys(group)
    -- Every message the group has not finished is in its ready index, pending
    -- or leased; it stops waiting for the group, and its lease token is revoked.
    local entries = call('ZRANGE', ready, 0, max_messages)
    if #entries > max_messages then error('pending limit corrupt') end
    for _, entry in ipairs(entries) do
        local seq = sequence_of(entry)
        local stored = call('HGET', state, seq)
        if stored then
            local token = cjson.decode(stored)[2]
            if token ~= '' then write('HDEL', tokens, token) end
        end
        if record(seq)[2] ~= topic then error('topic binding corrupt') end
        local pending = number(call('HGET', remaining, seq))
        if pending < 1 then error('terminal counter corrupt') end
        write('HSET', remaining, seq, pending - 1)
        if pending == 1 then write('ZADD', terminal, number(seq), seq) end
    end
    write('DEL', ready, state, done, dead)
    write('SREM', groups, group)
    write('HDEL', subscriptions, group)
    return {'ok', 1, #entries}
end)
