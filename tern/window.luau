tern.command({
	id = "open",
	title = "Open the swarm panel",
	icon = "reel",
	run = function(cx)
		cx.layout:new_tab({ command = "swarm ui" })
	end,
})

tern.command({
	id = "demo",
	title = "Play the swarm demo",
	icon = "play",
	run = function(cx)
		cx.layout:new_tab({ command = "swarm ui --demo" })
	end,
})
