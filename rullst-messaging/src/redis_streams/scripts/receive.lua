return mutate(function(timestamp)
    local group, limit, lease = ARGV[5], number(ARGV[6]), number(ARGV[7])
    if not group_guard(group) then return {'subscription'} end
    local ready, state = group_keys(group)
    local candidates = call('ZRANGEBYSCORE', ready, '-inf', timestamp, 'LIMIT', 0, limit)
    local response, due, used = {'ok'}, {}, {}
    local bytes = 0
    for _, entry in ipairs(candidates) do
        local seq = sequence_of(entry)
        local stored = call('HGET', state, seq)
        local data = stored and cjson.decode(stored) or {0, '', 0, '', 0}
        local delivery = {entry = entry, seq = seq, data = data}
        if number(data[1]) < max_attempts then
            local wire = frame(seq)
            if bytes + #wire > 4194304 then break end
            bytes = bytes + #wire
            local token = ARGV[7 + #response]
            if not token or used[token] or call('HEXISTS', tokens, token) ~= 0 then
                error('lease collision')
            end
            used[token] = true
            local expires = text(timestamp + lease)
            response[#response + 1] = {wire, number(data[1]) + 1, expires, token}
            delivery.token = token
        end
        due[#due + 1] = delivery
    end
    -- Everything is read; the writes start here.
    for _, delivery in ipairs(due) do
        local seq, data, token = delivery.seq, delivery.data, delivery.token
        if token then
            local expires = timestamp + lease
            if data[2] ~= '' then write('HDEL', tokens, data[2]) end
            write('HSET', state, seq, cjson.encode({number(data[1]) + 1, token, text(expires), '', 0}))
            write('HSET', tokens, token, cjson.encode({group, seq}))
            write('ZADD', ready, expires, delivery.entry)
        else
            finish_delivery(group, seq, data, 'delivery.max_attempts', timestamp)
        end
    end
    return response
end)
